# Updating Bluefox Reader

On **Home**, press **Check for updates**. Bluefox goes online only when you press it. The button also shows which version you have.

Version 0.1.0 does not have this button: update it once by hand, using the steps below.

## AppImage

Press **Update now**. Bluefox downloads the new file, checks it against the release's checksum and puts it in place of the old one. Close Bluefox and open it again. Your app menu entry keeps working.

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
