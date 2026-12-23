#!/usr/bin/env node
/**
 * release-body.mjs — generate the GitHub Release body from git history.
 *
 * Usage: node .github/scripts/release-body.mjs <tag> [outputFile] [--notes]
 *   <tag>        version tag, e.g. v0.5.0 (also accepts without the v prefix)
 *   outputFile   optional; defaults to stdout
 *   --notes      emit compact plain-text notes for latest.json instead of the
 *                full Markdown release body (no download table / commit links)
 *
 * Range: previous reachable version tag (exclusive) .. current tag (inclusive).
 * If the tag does not exist yet (manual workflow_dispatch), HEAD is used.
 * Commits are grouped by their `[ADD]` / `[IMP]` / `[REF]` / `[REM]` / `[FIX]`
 * prefix, matching the release layout of OopsHelper.
 */

import { execSync } from "node:child_process";
import { writeFileSync } from "node:fs";

const DEFAULT_REPO = "object-1ve/RustLaucnher";
const APP_NAME = "OopsLauncher";

const SECTIONS = [
  { type: "ADD", heading: "✨ 新功能" },
  { type: "IMP", heading: "⚡ 优化" },
  { type: "REF", heading: "♻️ 重构" },
  { type: "REM", heading: "🗑️ 移除" },
  { type: "FIX", heading: "🐛 修复" },
  { type: "OTHER", heading: "📦 其他" },
];

function tryExec(cmd) {
  try {
    return execSync(cmd, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    return null;
  }
}

function normalizeTag(raw) {
  return raw.startsWith("v") ? raw : `v${raw}`;
}

function previousTag(tag) {
  const out = tryExec(`git describe --tags --abbrev=0 ${tag}~1`);
  return out ? out.trim() : null;
}

function parseCommits(log) {
  const items = [];
  for (const record of log.split("\0")) {
    if (!record.trim()) continue;
    const [hashRaw, subjectRaw = ""] = record.split("\x1f");
    const hash = hashRaw.trim();
    if (!hash) continue;
    const subject = subjectRaw.trim();
    const match = subject.match(/^\[(ADD|IMP|REF|REM|FIX)\]\s*(.*)$/i);
    const type = match ? match[1].toUpperCase() : "OTHER";
    const text = (match ? match[2].trim() || subject : subject).trim();
    items.push({
      hash,
      short: hash.slice(0, 7),
      text,
      type,
    });
  }
  return items;
}

function grouped(items) {
  return SECTIONS.map((section) => ({
    ...section,
    entries: items.filter((item) => item.type === section.type),
  })).filter((section) => section.entries.length > 0);
}

function buildReleaseBody(version, items, repo) {
  const parts = [];
  for (const section of grouped(items)) {
    parts.push(`### ${section.heading}`, "");
    for (const item of section.entries) {
      parts.push(`- ${item.text}（[${item.short}](https://github.com/${repo}/commit/${item.hash})）`);
    }
    parts.push("");
  }
  if (items.length === 0) {
    parts.push("该版本没有新的提交。", "");
  }
  parts.push(
    "### ⏬ 下载",
    "",
    "| 平台 | 下载 |",
    "| --- | --- |",
    `| Windows · x86_64 · MSI | \`${APP_NAME}-${version}-windows-x64.msi\` |`,
    "",
    "校验值见 `SHA256SUMS.txt`，`latest.json` 为应用内更新清单。",
    "",
  );
  return parts.join("\n");
}

function buildUpdaterNotes(items) {
  const parts = [];
  for (const section of grouped(items)) {
    parts.push(section.heading);
    for (const item of section.entries) {
      parts.push(`- ${item.text}`);
    }
    parts.push("");
  }
  if (items.length === 0) {
    parts.push("该版本没有新的提交。");
  }
  return `${parts.join("\n").trimEnd()}\n`;
}

function main() {
  const args = process.argv.slice(2);
  const notes = args.includes("--notes");
  const positional = args.filter((arg) => arg !== "--notes");
  if (positional.length < 1 || positional.length > 2) {
    console.error("用法: node .github/scripts/release-body.mjs <tag> [outputFile] [--notes]");
    process.exit(2);
  }
  const tag = normalizeTag(positional[0]);
  const outFile = positional[1];
  const version = tag.replace(/^v/, "");

  const tagExists = tryExec(`git rev-parse --verify --quiet refs/tags/${tag}`) !== null;
  let range;
  if (tagExists) {
    const prevTag = previousTag(tag);
    range = prevTag ? `${prevTag}..${tag}` : tag;
  } else {
    range = "HEAD";
  }

  const log = tryExec(
    `git log --no-merges -z --format=%H%x1f%s --no-decorate ${range}`,
  );
  if (log === null) {
    console.error(`无法从 git 获取提交记录（范围: ${range}）。`);
    process.exit(1);
  }
  const items = parseCommits(log);
  const repo = process.env.GITHUB_REPOSITORY || DEFAULT_REPO;
  const body = notes ? buildUpdaterNotes(items) : buildReleaseBody(version, items, repo);

  if (outFile) {
    writeFileSync(outFile, body);
    console.log(`已写入 ${outFile}`);
  } else {
    process.stdout.write(body);
  }
}

main();
