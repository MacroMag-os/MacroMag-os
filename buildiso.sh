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
    xfce4 xfce4-terminal xfce4-power-manager xfce4-pulseaudio-plugin xfdashboard lightdm lightdm-gtk-greeter zenity shadow bash flatpak chromium gimp libreoffice mousepad thunar thunar-volman gvfs networkmanager network-manager-applet pipewire wireplumber pavucontrol xf86-video-nouveau xf86-video-amdgpu xf86-video-ati linux-firmware-amdgpu linux-firmware-i915 papirus-icon-theme parted e2fsprogs dosfstools grub-bios font-dejavu adwaita-icon-theme dropbear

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

mkdir -p "$ROOTFS/etc/chromium/policies/managed"
cat << "EOP" > "$ROOTFS/etc/chromium/policies/managed/macromag_no_blocks.json"
{
  "DownloadRestrictions": 0,
  "SafeBrowsingProtectionLevel": 0
}
EOP

mkdir -p "$ROOTFS/etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml" "$ROOTFS/etc/skel/Desktop"
cat << "EOX" > "$ROOTFS/etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml"
<?xml version="1.0" encoding="UTF-8"?>
<channel name="xfce4-panel" version="1.0">
  <property name="configver" type="int" value="2"/>
  <property name="panels" type="array">
    <value type="int" value="1"/>
    <value type="int" value="2"/>
    <property name="panel-1" type="empty">
      <property name="position" type="string" value="p=6;x=0;y=0"/>
      <property name="length" type="uint" value="100"/>
      <property name="position-locked" type="bool" value="true"/>
      <property name="size" type="uint" value="28"/>
      <property name="plugin-ids" type="array">
        <value type="int" value="1"/>
        <value type="int" value="2"/>
        <value type="int" value="3"/>
        <value type="int" value="4"/>
        <value type="int" value="5"/>
        <value type="int" value="6"/>
      </property>
    </property>
    <property name="panel-2" type="empty">
      <property name="position" type="string" value="p=10;x=512;y=740"/>
      <property name="length" type="uint" value="1"/>
      <property name="position-locked" type="bool" value="true"/>
      <property name="size" type="uint" value="48"/>
      <property name="autohide-behavior" type="uint" value="1"/>
      <property name="plugin-ids" type="array">
        <value type="int" value="10"/>
        <value type="int" value="11"/>
        <value type="int" value="12"/>
        <value type="int" value="13"/>
        <value type="int" value="14"/>
        <value type="int" value="15"/>
      </property>
    </property>
  </property>
  <property name="plugins" type="empty">
    <property name="plugin-1" type="string" value="applicationsmenu">
      <property name="button-title" type="string" value="MacroMag"/>
    </property>
    <property name="plugin-2" type="string" value="windowmenu"/>
    <property name="plugin-3" type="string" value="separator">
      <property name="expand" type="bool" value="true"/>
      <property name="style" type="uint" value="0"/>
    </property>
    <property name="plugin-4" type="string" value="systray"/>
    <property name="plugin-5" type="string" value="pulseaudio"/>
    <property name="plugin-6" type="string" value="clock"/>
    <property name="plugin-10" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfdashboard.desktop"/></property>
    </property>
    <property name="plugin-11" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfce4-terminal.desktop"/></property>
    </property>
    <property name="plugin-12" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="chromium.desktop"/></property>
    </property>
    <property name="plugin-13" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="thunar.desktop"/></property>
    </property>
    <property name="plugin-14" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="gimp.desktop"/></property>
    </property>
    <property name="plugin-15" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfce-settings-manager.desktop"/></property>
    </property>
  </property>
</channel>
EOX

cat << "EOI" > "$ROOTFS/usr/local/bin/macromag-installer"
#!/bin/sh
DISK=$(zenity --entry --title="MacroMag OS Installer" --text="Enter target disk device (e.g. /dev/sda or /dev/nvme0n1):" --entry-text="/dev/sda")
[ -z "$DISK" ] && exit 0
zenity --question --title="Confirm Disk Wipe" --text="WARNING: All data on $DISK will be erased and MacroMag OS will be installed permanently. Continue?" || exit 0
(
  echo "10"; echo "# Partitioning $DISK..."
  sudo parted -s "$DISK" mklabel msdos mkpart primary ext4 1MiB 100% set 1 boot on
  PART="${DISK}1"; [ -b "${DISK}p1" ] && PART="${DISK}p1"
  echo "30"; echo "# Formatting $PART..."
  sudo mkfs.ext4 -F "$PART"
  sudo mkdir -p /mnt/target && sudo mount "$PART" /mnt/target
  echo "55"; echo "# Copying MacroMag OS system files..."
  sudo cp -ax /bin /etc /home /lib /opt /root /sbin /usr /var /mnt/target/
  sudo mkdir -p /mnt/target/dev /mnt/target/proc /mnt/target/sys /mnt/target/run /mnt/target/tmp /mnt/target/boot
  sudo cp -a /boot/* /mnt/target/boot/ 2>/dev/null || true
  echo "85"; echo "# Installing GRUB bootloader..."
  sudo grub-install --boot-directory=/mnt/target/boot "$DISK"
  echo "100"; echo "# Done!"
) | zenity --progress --title="Installing MacroMag OS" --auto-close
zenity --info --title="Installation Complete" --text="MacroMag OS has been installed to $DISK! You can now reboot and remove the ISO."
EOI
chmod +x "$ROOTFS/usr/local/bin/macromag-installer"

cat << "EOD" > "$ROOTFS/etc/skel/Desktop/Install-MacroMag.desktop"
[Desktop Entry]
Type=Application
Name=Install MacroMag OS
Comment=Install MacroMag OS permanently to disk
Exec=/usr/local/bin/macromag-installer
Icon=system-software-install
Terminal=false
EOD
chmod +x "$ROOTFS/etc/skel/Desktop/Install-MacroMag.desktop"


mkdir -p "$ROOTFS/etc/chromium/policies/managed"
cat << "EOP" > "$ROOTFS/etc/chromium/policies/managed/macromag_no_blocks.json"
{
  "DownloadRestrictions": 0,
  "SafeBrowsingProtectionLevel": 0
}
EOP

mkdir -p "$ROOTFS/etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml" "$ROOTFS/etc/skel/Desktop"
cat << "EOX" > "$ROOTFS/etc/skel/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml"
<?xml version="1.0" encoding="UTF-8"?>
<channel name="xfce4-panel" version="1.0">
  <property name="configver" type="int" value="2"/>
  <property name="panels" type="array">
    <value type="int" value="1"/>
    <value type="int" value="2"/>
    <property name="panel-1" type="empty">
      <property name="position" type="string" value="p=6;x=0;y=0"/>
      <property name="length" type="uint" value="100"/>
      <property name="position-locked" type="bool" value="true"/>
      <property name="size" type="uint" value="28"/>
      <property name="plugin-ids" type="array">
        <value type="int" value="1"/>
        <value type="int" value="2"/>
        <value type="int" value="3"/>
        <value type="int" value="4"/>
        <value type="int" value="5"/>
        <value type="int" value="6"/>
      </property>
    </property>
    <property name="panel-2" type="empty">
      <property name="position" type="string" value="p=10;x=512;y=740"/>
      <property name="length" type="uint" value="1"/>
      <property name="position-locked" type="bool" value="true"/>
      <property name="size" type="uint" value="48"/>
      <property name="autohide-behavior" type="uint" value="1"/>
      <property name="plugin-ids" type="array">
        <value type="int" value="10"/>
        <value type="int" value="11"/>
        <value type="int" value="12"/>
        <value type="int" value="13"/>
        <value type="int" value="14"/>
        <value type="int" value="15"/>
      </property>
    </property>
  </property>
  <property name="plugins" type="empty">
    <property name="plugin-1" type="string" value="applicationsmenu">
      <property name="button-title" type="string" value="MacroMag"/>
    </property>
    <property name="plugin-2" type="string" value="windowmenu"/>
    <property name="plugin-3" type="string" value="separator">
      <property name="expand" type="bool" value="true"/>
      <property name="style" type="uint" value="0"/>
    </property>
    <property name="plugin-4" type="string" value="systray"/>
    <property name="plugin-5" type="string" value="pulseaudio"/>
    <property name="plugin-6" type="string" value="clock"/>
    <property name="plugin-10" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfdashboard.desktop"/></property>
    </property>
    <property name="plugin-11" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfce4-terminal.desktop"/></property>
    </property>
    <property name="plugin-12" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="chromium.desktop"/></property>
    </property>
    <property name="plugin-13" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="thunar.desktop"/></property>
    </property>
    <property name="plugin-14" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="gimp.desktop"/></property>
    </property>
    <property name="plugin-15" type="string" value="launcher">
      <property name="items" type="array"><value type="string" value="xfce-settings-manager.desktop"/></property>
    </property>
  </property>
</channel>
EOX

cat << "EOI" > "$ROOTFS/usr/local/bin/macromag-installer"
#!/bin/sh
DISK=$(zenity --entry --title="MacroMag OS Installer" --text="Enter target disk device (e.g. /dev/sda or /dev/nvme0n1):" --entry-text="/dev/sda")
[ -z "$DISK" ] && exit 0
zenity --question --title="Confirm Disk Wipe" --text="WARNING: All data on $DISK will be erased and MacroMag OS will be installed permanently. Continue?" || exit 0
(
  echo "10"; echo "# Partitioning $DISK..."
  sudo parted -s "$DISK" mklabel msdos mkpart primary ext4 1MiB 100% set 1 boot on
  PART="${DISK}1"; [ -b "${DISK}p1" ] && PART="${DISK}p1"
  echo "30"; echo "# Formatting $PART..."
  sudo mkfs.ext4 -F "$PART"
  sudo mkdir -p /mnt/target && sudo mount "$PART" /mnt/target
  echo "55"; echo "# Copying MacroMag OS system files..."
  sudo cp -ax /bin /etc /home /lib /opt /root /sbin /usr /var /mnt/target/
  sudo mkdir -p /mnt/target/dev /mnt/target/proc /mnt/target/sys /mnt/target/run /mnt/target/tmp /mnt/target/boot
  sudo cp -a /boot/* /mnt/target/boot/ 2>/dev/null || true
  echo "85"; echo "# Installing GRUB bootloader..."
  sudo grub-install --boot-directory=/mnt/target/boot "$DISK"
  echo "100"; echo "# Done!"
) | zenity --progress --title="Installing MacroMag OS" --auto-close
zenity --info --title="Installation Complete" --text="MacroMag OS has been installed to $DISK! You can now reboot and remove the ISO."
EOI
chmod +x "$ROOTFS/usr/local/bin/macromag-installer"

cat << "EOD" > "$ROOTFS/etc/skel/Desktop/Install-MacroMag.desktop"
[Desktop Entry]
Type=Application
Name=Install MacroMag OS
Comment=Install MacroMag OS permanently to disk
Exec=/usr/local/bin/macromag-installer
Icon=system-software-install
Terminal=false
EOD
chmod +x "$ROOTFS/etc/skel/Desktop/Install-MacroMag.desktop"

cp -rn "$ROOTFS/etc/skel/." "$ROOTFS/home/macromag/" 2>/dev/null || true
chown -R 101:101 "$ROOTFS/var/lib/lightdm"
chown -R 1000:1000 "$ROOTFS/home/macromag"

mkdir -p "$ROOTFS/var/log/lightdm" "$ROOTFS/etc/lightdm" "$ROOTFS/run/user/1000"
chown -R 101:101 "$ROOTFS/var/log/lightdm" "$ROOTFS/var/lib/lightdm"
chown -R 1000:1000 "$ROOTFS/run/user/1000"
chmod 700 "$ROOTFS/run/user/1000"

cat << 'EOL' > "$ROOTFS/etc/lightdm/lightdm.conf"
[LightDM]
run-directory=/run/lightdm

[Seat:*]
greeter-session=lightdm-gtk-greeter
user-session=xfce
session-wrapper=/etc/lightdm/Xsession
EOL

cat << 'EOG' > "$ROOTFS/etc/lightdm/lightdm-gtk-greeter.conf"
[greeter]
theme-name=Adwaita-dark
icon-theme-name=Papirus
font-name=DejaVu Sans 11
EOG

echo "exec startxfce4" > "$ROOTFS/home/macromag/.xinitrc"
echo "exec startxfce4" > "$ROOTFS/root/.xinitrc"
chmod +x "$ROOTFS/home/macromag/.xinitrc" "$ROOTFS/root/.xinitrc"
chown 1000:1000 "$ROOTFS/home/macromag/.xinitrc"


echo "=== [7/8] Aktualizacja zaleznosci modulow jadra (depmod) ==="
KVER=$(ls "$ROOTFS/lib/modules" | grep -v firmware | head -n 1)
[ -n "$KVER" ] && depmod -b "$ROOTFS" "$KVER"

echo "=== [8/8] Pakowanie initramfs i generowanie hybrydowego ISO (BIOS + UEFI) ==="
cp kernel/vmlinuz "$ISO_DIR/boot/vmlinuz"
mksquashfs "$ROOTFS" "$ISO_DIR/boot/filesystem.squashfs" -comp zstd -Xcompression-level 15 -noappend
MINI_INIT=$(mktemp -d)
mkdir -p "$MINI_INIT/bin" "$MINI_INIT/sbin" "$MINI_INIT/dev" "$MINI_INIT/proc" "$MINI_INIT/sys" "$MINI_INIT/mnt/iso" "$MINI_INIT/mnt/ro" "$MINI_INIT/mnt/rw" "$MINI_INIT/mnt/newroot" "$MINI_INIT/lib"
cp -a "$ROOTFS/bin/busybox" "$MINI_INIT/bin/"
cp -a "$ROOTFS/lib/ld-musl-"* "$MINI_INIT/lib/" 2>/dev/null || true
cp -a "$ROOTFS/lib/modules" "$MINI_INIT/lib/" 2>/dev/null || true
ln -s /bin/busybox "$MINI_INIT/bin/sh"
ln -s /bin/busybox "$MINI_INIT/bin/mount"
ln -s /bin/busybox "$MINI_INIT/bin/umount"
ln -s /bin/busybox "$MINI_INIT/bin/mkdir"
ln -s /bin/busybox "$MINI_INIT/bin/sleep"
ln -s /bin/busybox "$MINI_INIT/sbin/switch_root"
ln -s /bin/busybox "$MINI_INIT/sbin/modprobe"
cat << 'EOINIT' > "$MINI_INIT/init"
#!/bin/sh
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
for m in loop squashfs overlay isofs sr_mod cdrom sd_mod ata_piix ahci libahci mptspi vmw_pvscsi nvme virtio_blk virtio_pci usb_storage; do
    modprobe "$m" 2>/dev/null || true
done
FOUND=0
for i in 1 2 3 4 5 6 7 8 9 10; do
    for bdev in /sys/block/sr* /sys/block/sd* /sys/block/vd* /sys/block/nvme*; do
        [ -e "$bdev" ] || continue
        name=${bdev##*/}
        for dev in "/dev/$name" "/dev/${name}1" "/dev/${name}2" "/dev/${name}p1"; do
            if [ -b "$dev" ] && mount -o ro "$dev" /mnt/iso 2>/dev/null; then
                if [ -f /mnt/iso/boot/filesystem.squashfs ]; then
                    FOUND=1
                    break 3
                fi
                umount /mnt/iso 2>/dev/null || true
            fi
        done
    done
    sleep 1
done
mount -t squashfs -o loop,ro /mnt/iso/boot/filesystem.squashfs /mnt/ro
mount -t tmpfs -o size=1500M tmpfs /mnt/rw
mkdir -p /mnt/rw/upper /mnt/rw/work
mount -t overlay overlay -o lowerdir=/mnt/ro,upperdir=/mnt/rw/upper,workdir=/mnt/rw/work /mnt/newroot
mkdir -p /mnt/newroot/mnt/iso
mount --move /mnt/iso /mnt/newroot/mnt/iso 2>/dev/null || true
mount --move /proc /mnt/newroot/proc
mount --move /sys /mnt/newroot/sys
mount --move /dev /mnt/newroot/dev
exec switch_root /mnt/newroot /init
EOINIT
chmod +x "$MINI_INIT/init"
(cd "$MINI_INIT" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -6 > "$OLDPWD/$ISO_DIR/boot/initramfs.img")
rm -rf "$MINI_INIT"

cat << 'GRUBEOF' > "$ISO_DIR/boot/grub/grub.cfg"
set default=0
set timeout=3
menuentry "MacroMag OS Desktop (x86_64)" {
    linux /boot/vmlinuz quiet splash loglevel=0 vt.global_cursor_default=0 rootflags=size=3500M rw
    initrd /boot/initramfs.img
}
GRUBEOF

grub-mkrescue -o MacroMag-Desktop-x86_64.iso "$ISO_DIR"
