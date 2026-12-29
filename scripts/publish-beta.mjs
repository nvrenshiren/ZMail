// Only run in the write-enabled publisher. Never execute code from a downloaded artifact.
import { createHash } from "node:crypto"
import { readFile, readdir } from "node:fs/promises"
import { join } from "node:path"
import assert from "node:assert/strict"

const env = process.env
const repo = "nvrenshiren/ZMail"
const version = env.RELEASE_VERSION
const sha = env.GITHUB_SHA
assert.equal(env.GITHUB_REPOSITORY, repo)
assert.equal(env.GITHUB_REPOSITORY_ID, "1507590309")
assert.equal(env.GITHUB_EVENT_NAME, "push")
assert.equal(env.GITHUB_REF, "refs/heads/main")
assert.match(sha, /^[a-f0-9]{40}$/)
assert.match(version, /^0\.2\.([4-9]|[1-9][0-9]+)-beta\.[1-9][0-9]*$/)
assert.equal(version.split(".").at(-1), env.GITHUB_RUN_NUMBER)
assert.ok(env.GH_TOKEN)
const tag = "v" + version
const stem = "ZMail-" + tag + "-windows-x64"
const files = [stem + ".sha256", stem + ".zip", stem + ".zip.sig"]
const digest = bytes => createHash("sha256").update(bytes).digest("hex")
const url = "https://api.github.com/repos/" + repo
const expected = JSON.parse(env.RELEASE_DIGESTS)
const pkg = new Map()
assert.deepEqual((await readdir(env.ASSET_DIR)).sort(), files)
for (const name of files) {
  const bytes = await readFile(join(env.ASSET_DIR, name))
  assert.ok(bytes.length)
  assert.equal(digest(bytes), expected[name])
  pkg.set(name, bytes)
}

async function request(path, method = "GET", data) {
  const upload = Buffer.isBuffer(data)
  const endpoint = (upload ? "https://uploads.github.com/repos/" + repo : url) + path
  const response = await fetch(endpoint, {
    method,
    headers: {
      Authorization: "Bearer " + env.GH_TOKEN,
      Accept: "application/vnd.github+json",
      "Content-Type": upload ? "application/octet-stream" : "application/json"
    },
    body: upload ? data : JSON.stringify(data),
    signal: AbortSignal.timeout(120000)
  })
  if (!response.ok) throw Error(method + " " + path + " returned " + response.status)
  return response.json()
}

async function checkAssets(release, draft) {
  assert.equal(release.draft, draft)
  assert.equal(release.prerelease, true)
  assert.equal(release.tag_name, tag)
  assert.equal(release.target_commitish, sha)
  assert.deepEqual(release.assets.map(a => a.name).sort(), files)
  for (const asset of release.assets) {
    assert.equal(asset.state, "uploaded")
    assert.equal(asset.size, pkg.get(asset.name).length)
    assert.equal(asset.digest, "sha256:" + expected[asset.name])
    const publicUrl = "https://github.com/" + repo + "/releases/download/" + tag + "/" + asset.name
    if (!draft) assert.equal(asset.browser_download_url, publicUrl)
    // Authenticate only the GitHub API request for a private draft. Never forward credentials.
    const download = () => fetch(draft ? url + "/releases/assets/" + asset.id : publicUrl, {
      headers: draft ? { Authorization: "Bearer " + env.GH_TOKEN, Accept: "application/octet-stream" } : {},
      redirect: "manual", signal: AbortSignal.timeout(120000)
    })
    let response = await download()
    for (let attempt = 0; !draft && response.status === 404 && attempt < 4; attempt++) {
      await new Promise(resolve => setTimeout(resolve, 3000))
      response = await download()
    }
    if ([301, 302, 303, 307, 308].includes(response.status)) {
      const redirect = new URL(response.headers.get("location"))
      assert.equal(redirect.protocol, "https:")
      response = await fetch(redirect, { signal: AbortSignal.timeout(120000) })
    }
    if (!response.ok) throw Error("Download failed for " + asset.name + " (" + response.status + ")")
    assert.equal(digest(Buffer.from(await response.arrayBuffer())), expected[asset.name])
    console.log(draft ? "Draft verified" : "Public download verified", asset.name)
  }
}

const refs = await request("/git/matching-refs/tags/" + tag)
assert.ok(!refs.some(ref => ref.ref === "refs/tags/" + tag), "Refusing to replace an existing tag")
const notes = [
  "ZMail is a Windows desktop email client for multiple accounts with a unified inbox, attachment search and an optional local MCP server. ZMail is seeking SignPath Foundation code signing. This beta uses only the project's Tauri signatures.",
  "[Code signing policy](https://github.com/" + repo + "/blob/" + sha + "/docs/signing.md) · [Privacy policy and removal](https://github.com/" + repo + "/blob/" + sha + "/PRIVACY.md)",
  "**仅供 Windows x64 测试。此版本没有 Windows Authenticode 发布者签名，Windows 可能显示未知发布者或安全提示。**",
  "桌面端、MCP 服务与便携 ZIP 均已使用 ZMail 的 Tauri 项目密钥签名并独立验签。本版不进入正式更新渠道。",
  "下载 " + stem + ".zip、同名 .zip.sig 和 .sha256。核验后解压到新目录，保留两个程序的文件名，运行 zmail-" + tag + ".exe。升级前请退出托盘和独立 MCP 服务并备份数据。原 stdio 连接须按使用指南迁移到 Streamable HTTP，可沿用有效令牌。",
  "[签名政策、固定公钥及验签步骤](https://github.com/" + repo + "/blob/" + sha + "/docs/signing.md) · [使用指南](https://github.com/" + repo + "/blob/" + sha + "/docs/guide.md)",
  "Source " + sha + " · [GitHub Actions](https://github.com/" + repo + "/actions/runs/" + env.GITHUB_RUN_ID + ")",
  "### SHA-256\n\n" + pkg.get(stem + ".sha256").toString("utf8").trim().split(/\r?\n/).map(x => "    " + x).join("\n")
].join("\n\n")

const draft = await request("/releases", "POST", {
  tag_name: tag, target_commitish: sha, name: "ZMail " + tag + " · Windows x64",
  draft: true, prerelease: true, make_latest: "false", body: notes
})
assert.equal(draft.draft, true)
const path = "/releases/" + draft.id
console.log("Draft created", draft.id)
for (const [name, bytes] of pkg) {
  await request(path + "/assets?name=" + encodeURIComponent(name), "POST", bytes)
}
await checkAssets(await request(path), true)
await request(path, "PATCH", { draft: false, prerelease: true, make_latest: "false" })
const published = await request(path)
await checkAssets(published, false)
const ref = await request("/git/ref/tags/" + tag)
assert.equal(ref.object.sha, sha)
console.log("Verified GitHub pre-release", published.html_url)
