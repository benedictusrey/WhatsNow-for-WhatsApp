# Publish with GitHub Desktop

Maintained by [@benedictusrey](https://github.com/benedictusrey).

GitHub Desktop covers the commit and push steps of
[Release WhatsNow](RELEASING.md).

1. Open the existing **WhatsNow** repository and click **Fetch origin**.
2. Review **Changes**. `dist/`, `target/`, `node_modules/`, `backup/`, and session
   profiles must not be listed.
3. Commit with the summary `Release WhatsNow <version>`, then **Push origin**.
   Pushing publishes no installer and starts no workflow.
4. On GitHub, open **Actions**, choose **Build the macOS installer**, then
   **Run workflow** on the same branch. Download the DMG when it finishes.
5. Merge the three installers with `node scripts/merge-release.mjs dist/release`.
6. Under **Releases**, draft `v<version>`, paste `RELEASE_NOTES.md`, attach the four
   files from `dist/release/`, check them, and publish.
