#!/usr/bin/env bash
set -e

echo "=== [1/7] Kompilacja Rust workspace (VOS + MUR) dla ARM64 ==="
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=aarch64-linux-gnu-gcc
cargo build --release --target aarch64-unknown-linux-musl

ROOTFS="build_rootfs_arm64"
ISO_DIR="build_iso_arm64"
rm -rf "$ROOTFS" "$ISO_DIR"
mkdir -p "$ROOTFS" "$ISO_DIR/boot/grub" "$ISO_DIR/EFI/BOOT"

echo "=== [2/7] Pobieranie bazy musl + dynamicznego linkera (Alpine minirootfs aarch64) ==="
ALPINE_REL="https://dl-cdn.alpinelinux.org/alpine/v3.20/releases/aarch64"
ROOTFS_TAR=$(wget -qO- "$ALPINE_REL/" | grep -oE 'alpine-minirootfs-[0-9]+\.[0-9]+\.[0-9]+-aarch64\.tar\.gz' | head -n 1)
echo "Pobieranie: $ROOTFS_TAR"
wget -q "$ALPINE_REL/$ROOTFS_TAR" -O /tmp/alpine-arm64.tar.gz
tar -xzf /tmp/alpine-arm64.tar.gz -C "$ROOTFS"
rm -f /tmp/alpine-arm64.tar.gz

echo "=== [3/7] Instalacja statycznego curl (HTTPS) i certyfikatow SSL dla MUR ==="
mkdir -p "$ROOTFS/etc/apk" "$ROOTFS/etc/ssl/certs"
echo "https://dl-cdn.alpinelinux.org/alpine/v3.20/main" > "$ROOTFS/etc/apk/repositories"
wget -qO- "https://dl-cdn.alpinelinux.org/alpine/v3.20/main/x86_64/" | grep -oE 'apk-tools-static-[0-9][^"]*\.apk' | head -n 1 | xargs -I{} wget -q "https://dl-cdn.alpinelinux.org/alpine/v3.20/main/x86_64/{}" -O /tmp/apk-static.apk
tar -xzf /tmp/apk-static.apk -C /tmp sbin/apk.static 2>/dev/null || true
/tmp/sbin/apk.static --root "$ROOTFS" --arch aarch64 --initdb --allow-untrusted add curl ca-certificates
rm -rf /tmp/apk-static.apk /tmp/sbin

echo "=== [4/7] Wypakowanie niezbednych modulow jadra Linux LTS ARM64 (modloop-lts) ==="
mkdir -p "$ROOTFS/lib"
unsquashfs -f -d /tmp/modloop_arm64 kernel-arm64/modloop-lts
rm -rf /tmp/modloop_arm64/modules/*/kernel/drivers/gpu \
       /tmp/modloop_arm64/modules/*/kernel/drivers/media \
       /tmp/modloop_arm64/modules/*/kernel/drivers/infiniband \
       /tmp/modloop_arm64/modules/*/kernel/sound
cp -r /tmp/modloop_arm64/modules "$ROOTFS/lib/"
rm -rf /tmp/modloop_arm64

echo "=== [5/7] Pobieranie lekkiego firmware sieciowego z Alpine (aarch64) ==="
ALPINE_MAIN="https://dl-cdn.alpinelinux.org/alpine/v3.20/main/aarch64"
for pkg in linux-firmware-rtl_nic linux-firmware-rtlwifi linux-firmware-iwlwifi; do
    PKG_FILE=$(wget -qO- "$ALPINE_MAIN/" | grep -oE "${pkg}-[0-9][^\"]*\.apk" | head -n 1)
    if [ -n "$PKG_FILE" ]; then
        wget -q "$ALPINE_MAIN/$PKG_FILE" -O "/tmp/$PKG_FILE"
        tar -xzf "/tmp/$PKG_FILE" -C "$ROOTFS" --exclude=".PKGINFO" --exclude=".SIGN*" 2>/dev/null || true
        rm -f "/tmp/$PKG_FILE"
    fi
done

echo "=== [6/7] Instalacja binarek MacroMag VOS i MUR (aarch64) ==="
cp target/aarch64-unknown-linux-musl/release/vos "$ROOTFS/init"
cp target/aarch64-unknown-linux-musl/release/mur "$ROOTFS/usr/bin/mur"
chmod +x "$ROOTFS/init" "$ROOTFS/usr/bin/mur"
mkdir -p "$ROOTFS/etc/vos" "$ROOTFS/var/lib/mur"

echo "=== [7/7] Pakowanie initramfs i generowanie bootowalnego ISO UEFI (ARM64) ==="
cp kernel-arm64/vmlinuz "$ISO_DIR/boot/vmlinuz"
#!/bin/sh
mkdir -p "$ROOTFS/var/lib/macromag" "$ROOTFS/home" "$ROOTFS/tmp" "$ROOTFS/usr/bin"
printf "nameserver 1.1.1.1\nnameserver 8.8.8.8\n" > "$ROOTFS/etc/resolv.conf"
printf "root:x:0:0:root:/root:/bin/sh\n" > "$ROOTFS/etc/passwd"
printf "root:!:0:0:99999:7:::\n" > "$ROOTFS/etc/shadow"
chroot "$ROOTFS" apk add --no-cache bash curl shadow openssh tzdata 2>/dev/null || true
mv -f "$ROOTFS/init" "$ROOTFS/usr/bin/vos-init"
printf "#!/bin/sh\nmount -t proc proc /proc 2>/dev/null\nmount -t sysfs sysfs /sys 2>/dev/null\nmount -t devtmpfs devtmpfs /dev 2>/dev/null\nmkdir -p /dev/pts && mount -t devpts devpts /dev/pts 2>/dev/null\nudhcpc -i eth0 -s /usr/share/udhcpc/default.script -q -n 2>/dev/null || true\nntpd -n -q -p pool.ntp.org 2>/dev/null &\ndropbear -R 2>/dev/null || true\nif [ ! -f /var/lib/macromag/server_ready ]; then\n clear; echo \"=== MacroMag OS Server (CLI) Setup ===\"\n while true; do printf \"New admin username: \"; read -r U; U=$(echo \"$U\" | tr -cd a-z0-9_-); [ -n \"$U\" ] && [ \"$U\" != \"root\" ] && break; done\n adduser -s /bin/bash \"$U\" && passwd -l root >/dev/null 2>&1\n touch /var/lib/macromag/server_ready\nfi\nexec setsid cttyhack /usr/bin/vos-init\n" > "$ROOTFS/init" && chmod +x "$ROOTFS/init"
(cd "$ROOTFS" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -9 > "../$ISO_DIR/boot/initramfs.img")

cat << 'GRUBEOF' > "$ISO_DIR/boot/grub/grub.cfg"
set default=0
set timeout=3
menuentry "MacroMag OS (Full Server Edition ARM64 UEFI)" {
    linux /boot/vmlinuz console=tty0 console=ttyAMA0,115200 rw
    initrd /boot/initramfs.img
}
GRUBEOF

cp "$ISO_DIR/boot/grub/grub.cfg" "$ISO_DIR/EFI/BOOT/grub.cfg"

grub-mkimage -O arm64-efi -o "$ISO_DIR/EFI/BOOT/BOOTAA64.EFI" -p /boot/grub \
    part_gpt part_msdos fat iso9660 normal boot linux configfile search search_fs_file search_label

dd if=/dev/zero of=/tmp/efiboot-arm64.img bs=1M count=16
mkfs.vfat /tmp/efiboot-arm64.img
mmd -i /tmp/efiboot-arm64.img ::/EFI ::/EFI/BOOT
mcopy -i /tmp/efiboot-arm64.img "$ISO_DIR/EFI/BOOT/BOOTAA64.EFI" ::/EFI/BOOT/
mcopy -i /tmp/efiboot-arm64.img "$ISO_DIR/EFI/BOOT/grub.cfg" ::/EFI/BOOT/
cp /tmp/efiboot-arm64.img "$ISO_DIR/boot/efiboot.img"
rm -f /tmp/efiboot-arm64.img

xorriso -as mkisofs \
    -o MacroMag-aarch64.iso \
    -volid "MACROMAG_ARM64" \
    -e boot/efiboot.img \
    -no-emul-boot \
    -isohybrid-gpt-basdat \
    "$ISO_DIR"

zip -q MacroMag-aarch64-ISO.zip MacroMag-aarch64.iso
echo "=== GOTOWE: MacroMag-aarch64.iso + MacroMag-aarch64-ISO.zip ==="
