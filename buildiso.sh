#!/usr/bin/env bash
set -e

echo "=== [1/8] Sprawdzanie skompilowanych binarek Rust (VOS + MUR + Login + Sudo) ==="
if [ ! -f target/x86_64-unknown-linux-musl/release/vos ]; then
    cargo build --release --target x86_64-unknown-linux-musl
fi

ROOTFS="build_rootfs"
ISO_DIR="build_iso"
rm -rf "$ROOTFS" "$ISO_DIR"
mkdir -p "$ROOTFS" "$ISO_DIR/boot/grub"

echo "=== [2/8] Pobieranie bazy musl + dynamicznego linkera (Alpine minirootfs) ==="
ALPINE_REL="https://dl-cdn.alpinelinux.org/alpine/latest-stable/releases/x86_64"
ROOTFS_TAR=$(wget -qO- "$ALPINE_REL/" | grep -oE 'alpine-minirootfs-[0-9]+\.[0-9]+\.[0-9]+-x86_64\.tar\.gz' | head -n 1)
echo "Pobieranie: $ROOTFS_TAR"
wget -q "$ALPINE_REL/$ROOTFS_TAR" -O /tmp/alpine.tar.gz
tar -xzf /tmp/alpine.tar.gz -C "$ROOTFS"
rm -f /tmp/alpine.tar.gz

echo "=== [3/8] Instalacja statycznego curl (HTTPS) i certyfikatow SSL dla MUR ==="
mkdir -p "$ROOTFS/etc/ssl/certs" "$ROOTFS/usr/bin"
wget -q "https://curl.se/ca/cacert.pem" -O "$ROOTFS/etc/ssl/certs/ca-certificates.crt"
wget -q "https://github.com/moparisthebest/static-curl/releases/latest/download/curl-amd64" -O "$ROOTFS/usr/bin/curl"
chmod +x "$ROOTFS/usr/bin/curl"

echo "=== [4/8] Wypakowanie modulow jadra Linux LTS (ZACHOWUJEMY GPU I SOUND!) ==="
mkdir -p "$ROOTFS/lib"
unsquashfs -f -d /tmp/modloop kernel/modloop-lts
rm -rf /tmp/modloop/modules/*/kernel/drivers/media \
       /tmp/modloop/modules/*/kernel/drivers/infiniband
cp -r /tmp/modloop/modules "$ROOTFS/lib/"
rm -rf /tmp/modloop

echo "=== [5/8] Instalacja szkieletu GUI (Xorg + Mesa + Xfce + D-Bus + udev) ==="
cp /etc/resolv.conf "$ROOTFS/etc/resolv.conf"
chmod 644 "$ROOTFS/etc/resolv.conf"

sed -i "s|#.*community|http://dl-cdn.alpinelinux.org/alpine/latest-stable/community|" "$ROOTFS/etc/apk/repositories"
grep -q "community" "$ROOTFS/etc/apk/repositories" || echo "http://dl-cdn.alpinelinux.org/alpine/latest-stable/community" >> "$ROOTFS/etc/apk/repositories"
chroot "$ROOTFS" /sbin/apk update
chroot "$ROOTFS" /sbin/apk add --no-cache \
    linux-firmware-rtl_nic linux-firmware-rtlwifi \
    eudev dbus libinput mesa-dri-gallium mesa-egl mesa-gl \
    xorg-server xf86-video-fbdev xf86-video-vesa xf86-video-modesetting xf86-video-vmware kmod xf86-input-libinput xinit \
    xfce4 xfce4-terminal lightdm lightdm-gtk-greeter zenity shadow font-dejavu adwaita-icon-theme dropbear

chroot "$ROOTFS" /sbin/setup-udev -n 2>/dev/null || true

mkdir -p "$ROOTFS/etc/skel/.config/xfce4/terminal"
cat << 'EOF' > "$ROOTFS/etc/skel/.config/xfce4/terminal/terminalrc"
[Configuration]
CommandLoginShell=TRUE
CustomCommand=/bin/vos --shell
UseCustomCommand=TRUE
EOF

echo "exec startxfce4" > "$ROOTFS/etc/skel/.xinitrc"
chmod +x "$ROOTFS/etc/skel/.xinitrc"


mkdir -p "$ROOTFS/etc" "$ROOTFS/var/lib/lightdm" "$ROOTFS/run/dbus"
grep -q "^root:" "$ROOTFS/etc/passwd" || echo "root:x:0:0:root:/root:/bin/vos" >> "$ROOTFS/etc/passwd"
grep -q "^lightdm:" "$ROOTFS/etc/passwd" || echo "lightdm:x:101:101:LightDM:/var/lib/lightdm:/sbin/nologin" >> "$ROOTFS/etc/passwd"
grep -q "^lightdm:" "$ROOTFS/etc/group" || echo "lightdm:x:101:" >> "$ROOTFS/etc/group"
chown -R 101:101 "$ROOTFS/var/lib/lightdm"

echo "=== [6/8] Instalacja binarek MacroMag VOS, MUR, Login i Sudo ==="
cp target/x86_64-unknown-linux-musl/release/vos "$ROOTFS/init"
mkdir -p "$ROOTFS/bin" "$ROOTFS/usr/bin"
cp target/x86_64-unknown-linux-musl/release/vos "$ROOTFS/bin/vos"
cp target/x86_64-unknown-linux-musl/release/login "$ROOTFS/bin/vos-login"
cp target/x86_64-unknown-linux-musl/release/mur "$ROOTFS/usr/bin/mur"
cp target/x86_64-unknown-linux-musl/release/sudo "$ROOTFS/usr/bin/sudo"
cp target/x86_64-unknown-linux-musl/release/splash "$ROOTFS/bin/splash"
chmod +x "$ROOTFS/bin/splash"

chmod +x "$ROOTFS/init" "$ROOTFS/bin/vos" "$ROOTFS/bin/vos-login" "$ROOTFS/usr/bin/mur"
chown 0:0 "$ROOTFS/usr/bin/sudo"
chmod 4755 "$ROOTFS/usr/bin/sudo"

cat << 'EOF' > "$ROOTFS/usr/bin/startgui"
#!/bin/sh
sudo /sbin/udevd --daemon 2>/dev/null || true
sudo /sbin/udevadm trigger --action=add 2>/dev/null || true
sudo /sbin/udevadm settle 2>/dev/null || true
sudo mkdir -p /run/dbus
sudo /usr/bin/dbus-daemon --system --fork 2>/dev/null || true
cp -rn /etc/skel/. "$HOME/" 2>/dev/null || true
exec startx
EOF
chmod +x "$ROOTFS/usr/bin/startgui"

mkdir -p "$ROOTFS/etc/vos" "$ROOTFS/var/lib/mur"


rm -rf "$ROOTFS/var/cache/apk/"* "$ROOTFS/usr/share/man" "$ROOTFS/usr/share/doc" "$ROOTFS/usr/share/gtk-doc"
mkdir -p "$ROOTFS/home/macromag" "$ROOTFS/usr/local/bin" "$ROOTFS/var/lib/lightdm" "$ROOTFS/run/dbus"
grep -q "^root:" "$ROOTFS/etc/passwd" || echo "root:x:0:0:root:/root:/bin/sh" >> "$ROOTFS/etc/passwd"
grep -q "^lightdm:" "$ROOTFS/etc/passwd" || echo "lightdm:x:101:101:LightDM:/var/lib/lightdm:/sbin/nologin" >> "$ROOTFS/etc/passwd"
grep -q "^macromag:" "$ROOTFS/etc/passwd" || echo "macromag:x:1000:1000:MacroMag User:/home/macromag:/bin/sh" >> "$ROOTFS/etc/passwd"
grep -q "^lightdm:" "$ROOTFS/etc/group" || echo "lightdm:x:101:" >> "$ROOTFS/etc/group"
grep -q "^macromag:" "$ROOTFS/etc/group" || echo "macromag:x:1000:" >> "$ROOTFS/etc/group"
grep -q "^wheel:" "$ROOTFS/etc/group" && sed -i "s/^wheel:.*/wheel:x:10:macromag/" "$ROOTFS/etc/group" || echo "wheel:x:10:macromag" >> "$ROOTFS/etc/group"
echo "macromag:macromag" | chroot "$ROOTFS" /usr/sbin/chpasswd
echo "root:macromag" | chroot "$ROOTFS" /usr/sbin/chpasswd
cp -rn "$ROOTFS/etc/skel/." "$ROOTFS/home/macromag/" 2>/dev/null || true
chown -R 101:101 "$ROOTFS/var/lib/lightdm"
chown -R 1000:1000 "$ROOTFS/home/macromag"

echo "=== [7/8] Aktualizacja zaleznosci modulow jadra (depmod) ==="
KVER=$(ls "$ROOTFS/lib/modules" | grep -v firmware | head -n 1)
[ -n "$KVER" ] && depmod -b "$ROOTFS" "$KVER"

echo "=== [8/8] Pakowanie initramfs i generowanie hybrydowego ISO (BIOS + UEFI) ==="
cp kernel/vmlinuz "$ISO_DIR/boot/vmlinuz"
(cd "$ROOTFS" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -9 > "../$ISO_DIR/boot/initramfs.img")

cat << 'GRUBEOF' > "$ISO_DIR/boot/grub/grub.cfg"
set default=0
set timeout=3
menuentry "MacroMag OS Desktop (x86_64)" {
    linux /boot/vmlinuz quiet splash loglevel=0 vt.global_cursor_default=0 rootflags=size=2500M rw
    initrd /boot/initramfs.img
}
GRUBEOF

grub-mkrescue -o MacroMag-Desktop-x86_64.iso "$ISO_DIR"
