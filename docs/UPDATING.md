# Updating Bluefox Reader

Bluefox checks for a new version when it starts.

- **AppImage:** it downloads the new version by itself. Press **Restart** when the bar appears, or just open Bluefox next time.
- **Other downloads:** a bar offers **Download**, and you install the file as below.

After an update, a bar offers **What's new**, which opens the release notes.

To stop the check at start, press **Automatic updates** on **Home**. You can still press **Check for updates** there, and the button shows which version you have. Version 0.1.0 has no updater: update it once by hand.

## AppImage

With automatic updates off, press **Update now**. Bluefox downloads the new file, checks it against the release's checksum and puts it in place of the old one. Close Bluefox and open it again. Your app menu entry keeps working.

By hand: download [the newest AppImage](https://github.com/osspakistan/bluefox/releases/latest/download/Bluefox-Reader-x86_64.AppImage), allow it to run as a program, and replace your old file.

The folder holding the AppImage must be one you can write to, such as `~/Applications`.

## Ubuntu, Debian, Mint (.deb)

Press **Download**, or get [bluefox-reader.deb](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.deb). Then, in the folder where it was saved:

```sh
sudo apt install ./bluefox-reader.deb
```

## Fedora, RHEL (.rpm)

Get [bluefox-reader.rpm](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.rpm), then:

```sh
sudo dnf install ./bluefox-reader.rpm
```

## Arch, Manjaro

Get [bluefox-reader.pkg.tar.zst](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader.pkg.tar.zst), then:

```sh
sudo pacman -U bluefox-reader.pkg.tar.zst
```

## .tar.gz

Get [the newest archive](https://github.com/osspakistan/bluefox/releases/latest/download/bluefox-reader-linux-x86_64.tar.gz), delete your old `bluefox-reader` folder and unpack the new one.

## Good to know

- Your recent files and settings stay as they are.
- Packages are not yet in an online repository, so `apt upgrade` or `dnf upgrade` will not update Bluefox.
