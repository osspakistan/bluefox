# Tested downloads

Screenshots of Bluefox Reader 0.1.0 taken on 27 December 2026. Each system was a clean Docker container **without Pandoc or Poppler installed**, so these show that each download carries what it needs.

| System | Download | Word | PDF | Markdown | ODT |
| --- | --- | --- | --- | --- | --- |
| Ubuntu 24.04 | AppImage | ✅ | ✅ | ✅ | ✅ |
| Ubuntu 24.04 | `.deb` | ✅ | ✅ | ✅ | ✅ |
| Fedora | `.rpm` | ✅ | ✅ | ✅ | ✅ |
| Arch Linux | Arch package | ✅ | ✅ | ✅ | ✅ |
| Ubuntu 24.04 | `.tar.gz` | ✅ | ✅ | ✅ | ✅ |

## What this does not cover

- The containers use an X11 display without a graphics card. Wayland was checked by hand on one Ubuntu 26.04 laptop, with the AppImage.
- Tabs, Present mode and the other features were not exercised by these runs.

Run the same checks with:

```sh
editor/packaging/bluefox/test-packages.sh <downloads-folder> editor/packaging/bluefox/samples <results-folder>
```

## Ubuntu 24.04, AppImage

| Word | PDF |
| --- | --- |
| ![Word](screenshots/tested/ubuntu-24.04-appimage-docx.png) | ![PDF](screenshots/tested/ubuntu-24.04-appimage-pdf.png) |

| Markdown | ODT |
| --- | --- |
| ![Markdown](screenshots/tested/ubuntu-24.04-appimage-md.png) | ![ODT](screenshots/tested/ubuntu-24.04-appimage-odt.png) |

## Ubuntu 24.04, `.deb`

| Word | PDF |
| --- | --- |
| ![Word](screenshots/tested/ubuntu-24.04-deb-docx.png) | ![PDF](screenshots/tested/ubuntu-24.04-deb-pdf.png) |

| Markdown | ODT |
| --- | --- |
| ![Markdown](screenshots/tested/ubuntu-24.04-deb-md.png) | ![ODT](screenshots/tested/ubuntu-24.04-deb-odt.png) |

## Fedora, `.rpm`

| Word | PDF |
| --- | --- |
| ![Word](screenshots/tested/fedora-latest-rpm-docx.png) | ![PDF](screenshots/tested/fedora-latest-rpm-pdf.png) |

| Markdown | ODT |
| --- | --- |
| ![Markdown](screenshots/tested/fedora-latest-rpm-md.png) | ![ODT](screenshots/tested/fedora-latest-rpm-odt.png) |

## Arch Linux, Arch package

| Word | PDF |
| --- | --- |
| ![Word](screenshots/tested/archlinux-latest-arch-docx.png) | ![PDF](screenshots/tested/archlinux-latest-arch-pdf.png) |

| Markdown | ODT |
| --- | --- |
| ![Markdown](screenshots/tested/archlinux-latest-arch-md.png) | ![ODT](screenshots/tested/archlinux-latest-arch-odt.png) |

## Ubuntu 24.04, `.tar.gz`

| Word | PDF |
| --- | --- |
| ![Word](screenshots/tested/ubuntu-24.04-tar-docx.png) | ![PDF](screenshots/tested/ubuntu-24.04-tar-pdf.png) |

| Markdown | ODT |
| --- | --- |
| ![Markdown](screenshots/tested/ubuntu-24.04-tar-md.png) | ![ODT](screenshots/tested/ubuntu-24.04-tar-odt.png) |

## Ubuntu 22.04 and Debian 12, with a graphics card

Without a graphics card, these two show a blank window. With the laptop's Intel graphics passed into the container they draw correctly. These two screenshots are from the build before the keyboard library fix.

| Ubuntu 22.04, AppImage | Debian 12, `.tar.gz` |
| --- | --- |
| ![Ubuntu 22.04](screenshots/tested/ubuntu-22.04-graphics-card.png) | ![Debian 12](screenshots/tested/debian-12-graphics-card.png) |
