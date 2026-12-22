//! System icon extraction for files, folders, shortcuts and packaged apps.
//!
//! Ported from the original OopsLauncher implementation: Shell
//! `IShellItemImageFactory::GetImage`, transparent padding trimmed, resized
//! with premultiplied alpha, then PNG-encoded. Two layers of caching exist:
//! this process-wide byte cache (keyed by directory/extension/path/size) and
//! the GPUI `Image` cache owned by the view.

pub const DEFAULT_ICON_SIZE: u32 = 128;

#[cfg(target_os = "windows")]
mod win_icon {
    use std::collections::{HashMap, VecDeque};
    use std::io::Cursor;
    use std::path::{Path, PathBuf};
    use std::sync::LazyLock;

    use image::{
        ImageBuffer, ImageFormat, Rgba,
        imageops::{FilterType, flip_vertical, resize},
    };
    use parking_lot::Mutex;
    use windows::{
        Win32::Foundation::SIZE,
        Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW},
        Win32::System::Com::CoTaskMemFree,
        Win32::UI::Shell::PropertiesSystem::PROPERTYKEY,
        Win32::UI::Shell::{
            IShellItem, IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName,
            SHLoadIndirectString, SIIGBF_ICONONLY,
        },
        core::{ComInterface, GUID, HSTRING, PCWSTR},
    };

    use crate::platform::{apps_folder_app_id, create_apps_folder_item, ensure_com_ready};

    const ICON_SIZE_MIN: u32 = 16;
    const ICON_SIZE_MAX: u32 = 256;
    const PER_FILE_ICON_EXTS: &[&str] = &[
        "exe", "lnk", "ico", "url", "msi", "scr", "cpl", "com", "pif", "bat", "cmd", "ps1",
        "vbs", "jar", "dll", "ocx",
    ];
    const ICON_CACHE_LIMIT: usize = 512;
    const CONTENT_ALPHA_THRESHOLD: u8 = 128;
    const CONTENT_PADDING: u32 = 1;

    const PKEY_PACKAGE_FULL_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 21,
    };
    const PKEY_PACKAGE_INSTALL_PATH: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 15,
    };
    const PKEY_PACKAGE_FAMILY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 17,
    };
    const PKEY_TILE_SMALL_LOGO_PATH: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x86d40b4d_9069_443c_819a_2a54090dccec),
        pid: 2,
    };

    struct IconCache {
        entries: HashMap<String, Vec<u8>>,
        order: VecDeque<String>,
    }

    impl IconCache {
        fn insert(&mut self, key: String, icon: Vec<u8>) {
            if self.entries.len() >= ICON_CACHE_LIMIT {
                let drop_count = ICON_CACHE_LIMIT / 4 + 1;
                for _ in 0..drop_count {
                    if let Some(oldest) = self.order.pop_front() {
                        self.entries.remove(&oldest);
                    }
                }
            }
            self.order.push_back(key.clone());
            self.entries.insert(key, icon);
        }
    }

    static ICON_CACHE: LazyLock<Mutex<IconCache>> = LazyLock::new(|| {
        Mutex::new(IconCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
        })
    });

    pub(super) fn cache_key(path: &Path, size: u32) -> String {
        if let Some(app_id) = path.to_str().and_then(apps_folder_app_id) {
            return format!("app:{size}:{}", app_id.to_lowercase());
        }
        if path.is_dir() {
            return format!("dir:{size}");
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if PER_FILE_ICON_EXTS.contains(&ext.as_str()) {
            format!("file:{size}:{}", path.to_string_lossy().to_lowercase())
        } else {
            format!("ext:{size}:{ext}")
        }
    }

    /// Return encoded PNG bytes for `path` at `size`×`size`.
    pub fn get_file_icon_png(path: &Path, size: u32) -> Result<Vec<u8>, String> {
        let size = size.clamp(ICON_SIZE_MIN, ICON_SIZE_MAX);
        let path_str = path.to_str().ok_or("invalid path")?;
        let key = cache_key(path, size);
        if let Some(cached) = ICON_CACHE.lock().entries.get(&key) {
            return Ok(cached.clone());
        }
        let icon = extract_icon(path_str, size)?;
        ICON_CACHE.lock().insert(key, icon.clone());
        Ok(icon)
    }

    fn extract_icon(path_str: &str, size: u32) -> Result<Vec<u8>, String> {
        ensure_com_ready();

        let mut apps_folder_item: Option<IShellItem> = None;
        if let Some(app_id) = apps_folder_app_id(path_str) {
            let shell_item: IShellItem = create_apps_folder_item(app_id)
                .map_err(|e| format!("Failed to create shell item: {e}"))?;
            if let Ok(item2) = shell_item.cast::<IShellItem2>()
                && let Some(logo_path) = apps_folder_app_list_logo(&item2, size)
                && let Ok(image) = image::open(&logo_path)
            {
                let image = image.to_rgba8();
                if content_bounds(&image).is_some() {
                    return Ok(image_buffer_to_png(normalize_icon(image, size)));
                }
            }
            apps_folder_item = Some(shell_item);
        }

        let factory: IShellItemImageFactory = if let Some(item) = apps_folder_item {
            item.cast()
                .map_err(|e| format!("Failed to get image factory: {e}"))?
        } else {
            // SHCreateItemFromParsingName only accepts backslashes.
            let shell_path = path_str.replace('/', "\\");
            let h_path = HSTRING::from(shell_path.as_str());
            unsafe {
                SHCreateItemFromParsingName(PCWSTR(h_path.as_ptr()), None)
                    .map_err(|e| format!("Failed to create shell item: {e}"))?
            }
        };

        let image_buffer = get_image_buffer(&factory, size as i32)?;
        Ok(image_buffer_to_png(normalize_icon(image_buffer, size)))
    }

    unsafe fn shell_item_string(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
        unsafe {
            let ptr = item.GetString(key).ok()?;
            let value = ptr.to_string().ok().filter(|v| !v.is_empty());
            CoTaskMemFree(Some(ptr.0 as *const _));
            value
        }
    }

    pub(super) fn pick_targetsize_asset<'a>(
        names: impl Iterator<Item = &'a str>,
        stem: &str,
        size: u32,
    ) -> Option<String> {
        let prefix = format!("{}.targetsize-", stem.to_lowercase());
        let mut best: Option<(u32, bool, String)> = None;
        for name in names {
            let lower = name.to_lowercase();
            let Some(rest) = lower
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(".png"))
            else {
                continue;
            };
            let (num, qualifier) = match rest.split_once('_') {
                Some((num, qualifier)) => (num, Some(qualifier)),
                None => (rest, None),
            };
            if qualifier.is_some_and(|q| q.contains("contrast")) {
                continue;
            }
            let Ok(asset_size) = num.parse::<u32>() else {
                continue;
            };
            let plain = qualifier.is_none();
            let better = match &best {
                None => true,
                Some((best_size, best_plain, _)) => {
                    let fits = asset_size >= size;
                    let best_fits = *best_size >= size;
                    match (fits, best_fits) {
                        (true, false) => true,
                        (false, true) => false,
                        (true, true) => {
                            asset_size < *best_size
                                || (asset_size == *best_size && plain && !*best_plain)
                        }
                        (false, false) => {
                            asset_size > *best_size
                                || (asset_size == *best_size && plain && !*best_plain)
                        }
                    }
                }
            };
            if better {
                best = Some((asset_size, plain, name.to_string()));
            }
        }
        best.map(|(_, _, name)| name)
    }

    fn find_targetsize_in_subdirs(
        dir: &Path,
        stem: &str,
        size: u32,
        max_depth: u32,
    ) -> Option<PathBuf> {
        let mut names = Vec::new();
        let mut subdirs = Vec::new();
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if entry.path().is_dir() {
                if max_depth > 0 {
                    subdirs.push(entry.path());
                }
            } else {
                names.push(name);
            }
        }
        if let Some(name) = pick_targetsize_asset(names.iter().map(String::as_str), stem, size) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        for subdir in subdirs {
            if let Some(found) = find_targetsize_in_subdirs(&subdir, stem, size, max_depth - 1) {
                return Some(found);
            }
        }
        None
    }

    fn apps_folder_app_list_logo(item: &IShellItem2, size: u32) -> Option<PathBuf> {
        unsafe {
            let package_full_name = shell_item_string(item, &PKEY_PACKAGE_FULL_NAME)?;
            let package_family_name =
                shell_item_string(item, &PKEY_PACKAGE_FAMILY_NAME).unwrap_or_default();
            let install_path = shell_item_string(item, &PKEY_PACKAGE_INSTALL_PATH)?;
            let small_logo = shell_item_string(item, &PKEY_TILE_SMALL_LOGO_PATH)?;

            let install_dir = Path::new(&install_path);
            let normalized_logo = small_logo.replace('/', "\\");
            let logo_relative = Path::new(&normalized_logo);
            let stem = logo_relative.file_stem()?.to_str()?;
            let logo_uri = small_logo.replace('\\', "/");
            let mut candidate_dirs = Vec::new();
            let mut resolved_logo: Option<PathBuf> = None;

            let mut indirects = vec![format!(
                "@{{{package_full_name}?ms-resource:///Files/{logo_uri}}}"
            )];
            if !package_family_name.is_empty() {
                indirects.push(format!(
                    "@{{{package_full_name}?ms-resource://{package_family_name}/Files/{logo_uri}}}"
                ));
            }
            let mut buffer = vec![0u16; 32768];
            for indirect in indirects {
                let h_indirect = HSTRING::from(indirect.as_str());
                if SHLoadIndirectString(PCWSTR(h_indirect.as_ptr()), &mut buffer, None).is_err() {
                    continue;
                }
                let resolved = String::from_utf16_lossy(&buffer);
                let resolved = resolved.trim_end_matches('\0');
                if resolved.is_empty() {
                    continue;
                }
                let resolved_path = PathBuf::from(resolved);
                if let Some(dir) = resolved_path.parent() {
                    candidate_dirs.push(dir.to_path_buf());
                }
                if resolved_path.is_file() {
                    resolved_logo = Some(resolved_path);
                    break;
                }
            }

            let logo_dir =
                install_dir.join(logo_relative.parent().unwrap_or_else(|| Path::new("")));
            candidate_dirs.push(logo_dir.clone());

            for dir in &candidate_dirs {
                let Ok(entries) = std::fs::read_dir(dir) else {
                    continue;
                };
                let names: Vec<String> = entries
                    .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                    .collect();
                if let Some(name) =
                    pick_targetsize_asset(names.iter().map(String::as_str), stem, size)
                {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
            if let Some(found) = find_targetsize_in_subdirs(&logo_dir, stem, size, 2) {
                return Some(found);
            }
            if resolved_logo.is_some() {
                return resolved_logo;
            }
            let direct = install_dir.join(logo_relative);
            direct.is_file().then_some(direct)
        }
    }

    fn get_image_buffer(
        factory: &IShellItemImageFactory,
        size: i32,
    ) -> Result<ImageBuffer<Rgba<u8>, Vec<u8>>, String> {
        unsafe {
            let h_bitmap = factory
                .GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)
                .map_err(|e| format!("Failed to get image: {e}"))?;

            let mut bitmap = BITMAP::default();
            GetObjectW(
                h_bitmap,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bitmap as *mut _ as _),
            );
            let width = bitmap.bmWidth as u32;
            let height = bitmap.bmHeight as u32;

            if bitmap.bmBits.is_null() || width == 0 || height == 0 {
                DeleteObject(h_bitmap);
                return Err("Bitmap bits are null".to_string());
            }
            let pixel_data = std::slice::from_raw_parts(
                bitmap.bmBits as *const u8,
                (width * height * 4) as usize,
            );
            let mut buffer =
                ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, pixel_data.to_vec())
                    .ok_or("Failed to create image buffer")?;

            for pixel in buffer.pixels_mut() {
                let b = pixel[0];
                let r = pixel[2];
                pixel[0] = r;
                pixel[2] = b;
            }
            DeleteObject(h_bitmap);
            Ok(flip_vertical(&buffer))
        }
    }

    pub(super) fn normalize_icon(
        buffer: ImageBuffer<Rgba<u8>, Vec<u8>>,
        size: u32,
    ) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
        let Some((x0, y0, x1, y1)) = content_bounds(&buffer) else {
            return buffer;
        };
        let x0 = x0.saturating_sub(CONTENT_PADDING);
        let y0 = y0.saturating_sub(CONTENT_PADDING);
        let x1 = (x1 + CONTENT_PADDING).min(buffer.width() - 1);
        let y1 = (y1 + CONTENT_PADDING).min(buffer.height() - 1);
        let crop_w = x1 - x0 + 1;
        let crop_h = y1 - y0 + 1;
        let target = size.max(1);

        if x0 == 0
            && y0 == 0
            && buffer.width() == target
            && buffer.height() == target
            && crop_w == target
            && crop_h == target
        {
            return buffer;
        }

        let scale = target as f32 / crop_w.max(crop_h) as f32;
        let new_w = ((crop_w as f32 * scale).round() as u32).clamp(1, target);
        let new_h = ((crop_h as f32 * scale).round() as u32).clamp(1, target);

        let cropped = image::imageops::crop_imm(&buffer, x0, y0, crop_w, crop_h).to_image();
        let resized = resize_premultiplied(&cropped, new_w, new_h);

        let mut canvas = ImageBuffer::from_pixel(target, target, Rgba([0, 0, 0, 0]));
        image::imageops::replace(
            &mut canvas,
            &resized,
            ((target - new_w) / 2) as i64,
            ((target - new_h) / 2) as i64,
        );
        canvas
    }

    fn content_bounds(buffer: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> Option<(u32, u32, u32, u32)> {
        bounds_with_alpha(buffer, CONTENT_ALPHA_THRESHOLD)
            .or_else(|| bounds_with_alpha(buffer, 1))
    }

    fn bounds_with_alpha(
        buffer: &ImageBuffer<Rgba<u8>, Vec<u8>>,
        min_alpha: u8,
    ) -> Option<(u32, u32, u32, u32)> {
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0;
        let mut max_y = 0;
        let mut found = false;
        for (x, y, pixel) in buffer.enumerate_pixels() {
            if pixel[3] >= min_alpha {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
        found.then_some((min_x, min_y, max_x, max_y))
    }

    fn resize_premultiplied(
        buffer: &ImageBuffer<Rgba<u8>, Vec<u8>>,
        width: u32,
        height: u32,
    ) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
        let mut premultiplied = buffer.clone();
        for pixel in premultiplied.pixels_mut() {
            let alpha = pixel[3] as u32;
            for channel in &mut pixel.0[..3] {
                *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
            }
        }
        let mut resized = resize(&premultiplied, width, height, FilterType::Triangle);
        for pixel in resized.pixels_mut() {
            let alpha = pixel[3] as u32;
            if alpha == 0 {
                pixel.0[..3].fill(0);
            } else if alpha < 255 {
                for channel in &mut pixel.0[..3] {
                    *channel = (((*channel as u32 * 255) + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        resized
    }

    fn image_buffer_to_png(buffer: ImageBuffer<Rgba<u8>, Vec<u8>>) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        buffer
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("PNG encode of RGBA buffer cannot fail");
        cursor.into_inner()
    }
}

#[cfg(target_os = "windows")]
pub use win_icon::get_file_icon_png;

#[cfg(not(target_os = "windows"))]
pub fn get_file_icon_png(_path: &Path, _size: u32) -> Result<Vec<u8>, String> {
    Err("system icon extraction is only implemented on Windows".to_string())
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "windows")]
    mod windows_tests {
        use super::super::win_icon::{cache_key, normalize_icon, pick_targetsize_asset};
        use image::{ImageBuffer, Rgba};
        use std::path::Path;

        #[test]
        fn cache_key_groups_files_by_extension() {
            let a = cache_key(Path::new(r"C:\dir\a.txt"), 32);
            let b = cache_key(Path::new(r"C:\other\b.TXT"), 32);
            assert_eq!(a, b);
            assert_ne!(a, cache_key(Path::new(r"C:\dir\a.txt"), 64));
        }

        #[test]
        fn cache_key_separates_per_file_icon_types() {
            let one = cache_key(Path::new(r"C:\dir\one.exe"), 32);
            let two = cache_key(Path::new(r"C:\dir\two.exe"), 32);
            assert_ne!(one, two);
            assert_ne!(
                cache_key(Path::new(r"C:\Windows"), 32),
                cache_key(Path::new(r"C:\Windows\hosts"), 32)
            );
        }

        #[test]
        fn cache_key_separates_apps_folder_apps() {
            let calc = cache_key(
                Path::new(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
                32,
            );
            let photos = cache_key(
                Path::new(r"shell:AppsFolder\Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
                32,
            );
            assert!(calc.starts_with("app:32:"));
            assert_ne!(calc, photos);
        }

        #[test]
        fn normalize_icon_scales_padded_icon_to_fill_canvas() {
            let mut canvas = ImageBuffer::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
            for y in 24..40 {
                for x in 24..40 {
                    canvas.put_pixel(x, y, Rgba([255, 0, 0, 255]));
                }
            }
            let out = normalize_icon(canvas, 32);
            assert_eq!(out.dimensions(), (32, 32));
            assert!(out.get_pixel(16, 16)[3] >= 250, "center pixel stays opaque");
            assert_eq!(out.get_pixel(0, 0)[3], 0, "corners stay transparent");
            let opaque_x: Vec<u32> = out
                .enumerate_pixels()
                .filter(|(_, _, px)| px[3] >= 128)
                .map(|(x, _, _)| x)
                .collect();
            let min_x = *opaque_x.iter().min().unwrap();
            let max_x = *opaque_x.iter().max().unwrap();
            assert!(max_x - min_x + 1 >= 26, "padded 16px icon fills the 32px canvas");
        }

        #[test]
        fn pick_targetsize_prefers_smallest_asset_at_least_target() {
            let names = [
                "logo.targetsize-32.png",
                "logo.targetsize-48.png",
                "logo.targetsize-64.png",
                "logo.targetsize-256_altform-unplated.png",
                "logo.targetsize-48_contrast-black.png",
            ];
            let picked = pick_targetsize_asset(names.iter().copied(), "logo", 44).unwrap();
            assert_eq!(picked, "logo.targetsize-48.png");
        }
    }
}
