// Offline contract checks. No GitHub credentials or real release operations.
import { test } from "node:test"
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { mkdtemp, writeFile, unlink, rmdir } from "node:fs/promises"
import { join } from "node:path"
import { tmpdir } from "node:os"

const sha = "a".repeat(40)
const version = "0.2.4-beta.1"
const repo = "nvrenshiren/ZMail"
const dir = await mkdtemp(join(tmpdir(), "zmail-publish-"))
const digests = {}
for (const ext of ["zip", "zip.sig", "sha256"]) {
  const name = "ZMail-v" + version + "-windows-x64." + ext
  await writeFile(join(dir, name), name)
  digests[name] = createHash("sha256").update(name).digest("hex")
}
Object.assign(process.env, {
  GITHUB_EVENT_NAME: "push", GITHUB_REF: "refs/heads/main", GITHUB_SHA: sha,
  GITHUB_RUN_NUMBER: "1", GITHUB_REPOSITORY_ID: "1507590309", GITHUB_REPOSITORY: repo,
  ASSET_DIR: dir, RELEASE_DIGESTS: JSON.stringify(digests), GH_TOKEN: "test-only"
})
try {
  for (const scenario of ["success", "changed draft", "existing tag", "out of scope", "wrong run", "missing asset"]) {
    await test(scenario, async () => {
      process.env.RELEASE_VERSION = scenario === "out of scope" ? "0.3.0-beta.1"
        : scenario === "wrong run" ? "0.2.4-beta.2" : version
      const release = { id: 12, assets: [], html_url: "mock release" }
      let published = false
      let checked = 0
      globalThis.fetch = async (input, options) => {
        const u = new URL(input)
        const path = u.pathname
        if (path.includes("/git/matching-refs/")) {
          return Response.json(scenario === "existing tag" ? [{ref: "refs/tags/v" + version}] : [])
        }
        if (options.method === "POST" && path.endsWith("/releases")) {
          Object.assign(release, JSON.parse(options.body))
          assert.ok(release.draft && release.prerelease)
          assert.equal(release.make_latest, "false")
          assert.ok(release.body.includes("[Code signing policy]"))
          assert.ok(release.body.includes("/PRIVACY.md"))
          assert.ok(release.body.includes("no Windows Authenticode") || release.body.includes("没有 Windows Authenticode"))
        } else if (options.method === "POST" && path.endsWith("/assets")) {
          const name = u.searchParams.get("name")
          release.assets.push({
            name, id: release.assets.length, state: "uploaded", size: options.body.length,
            digest: "sha256:" + digests[name],
            browser_download_url: "https://github.com/" + repo + "/releases/download/v" + version + "/" + name
          })
        } else if (path.includes("/releases/assets/")) {
          assert.ok(options.headers.Authorization)
          return new Response(scenario === "changed draft" ? "wrong" : release.assets[path.split("/").at(-1)].name)
        } else if (path.includes("/releases/download/")) {
          assert.ok(!options.headers.Authorization)
          checked++
          return new Response(path.split("/").at(-1))
        } else if (options.method === "PATCH") {
          const changes = JSON.parse(options.body)
          assert.deepEqual(changes, {draft: false, prerelease: true, make_latest: "false"})
          Object.assign(release, changes)
          published = true
        } else if (path.endsWith("/releases/12")) {
          if (scenario === "missing asset") release.assets.pop()
        } else if (path.includes("/git/ref/tags/")) {
          return Response.json({object: {sha}})
        } else throw Error("Unexpected endpoint " + path)
        return Response.json(release)
      }
      const run = import("./publish-beta.mjs?test=" + encodeURIComponent(scenario))
      if (scenario === "success") {
        await run
        assert.equal(checked, 3)
      } else await assert.rejects(run)
      assert.equal(published, scenario === "success")
    })
  }
} finally {
  for (const name in digests) await unlink(join(dir, name))
  await rmdir(dir)
}
