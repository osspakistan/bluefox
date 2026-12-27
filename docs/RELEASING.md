# Releasing Bluefox Reader

A release is made by pushing a version tag. GitHub does the rest.

## Steps

1. **Choose the version.** Follow [Semantic Versioning](https://semver.org): `0.1.1` for fixes, `0.2.0` for new features.
2. **Set it** in `editor/Cargo.toml`, then run `cargo check` in `editor/` so `Cargo.lock` follows. Add the version to the `<releases>` list in `editor/packaging/bluefox/bluefox-reader.appdata.xml`.
3. **Write the changelog.** In `CHANGELOG.md`, add `## [x.y.z] - YYYY-MM-DD` with what changed, in words a user understands. It becomes the release notes.
4. **Commit and push** to `main`, and wait for CI to pass.
5. **Tag and push:**

   ```sh
   git tag -a v0.1.0 -m "Bluefox Reader 0.1.0"
   git push origin v0.1.0
   ```

6. **Wait** for the [Release workflow](https://github.com/osspakistan/bluefox/actions/workflows/release.yml). It builds five downloads, installs each on clean systems, opens sample documents and creates a **draft** release. A failure stops it before the draft.
7. **Check the draft** on the [Releases page](https://github.com/osspakistan/bluefox/releases): download one file and try it. Then press **Publish release**.

The README's download buttons point at the newest published release, so they need no editing. The file names have no version in them for that reason.

## What the automatic checks miss

The test systems have no graphics card and use an X11 display. Before publishing, run the download on a real Wayland desktop, and try tabs, Present and opening a file from the file manager.

## Trying the pipeline without releasing

Open the Release workflow and press **Run workflow**. The downloads and test screenshots are attached to the run.

## If something goes wrong

- **The workflow failed:** fix it on `main`, then move the tag with `git tag -f -a v0.1.0` and `git push -f origin v0.1.0`. Only do this while the release is unpublished.
- **A published release is broken:** release a new patch version. Do not replace files that people may already have downloaded.
