# Storage pools, disk images, removing a VM

Parent skill: `/usr/share/armbian-agent-skills/armbian-virtualization/SKILL.md`.
Ask before you remove a pool, a volume or a disk image.

- Default image folder: `/var/lib/libvirt/images/`. It is on the root disk: an SD card fills and wears.
- VM definitions: `/etc/libvirt/qemu/<vm>.xml`. Change them with `virsh edit`, not by hand.
- `virt-install` creates a pool for a folder at first use. List: `sudo virsh pool-list --all`, `sudo virsh vol-list <pool>`.

A pool on another disk. Mount the disk first: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

```
sudo virsh pool-define-as vmdisk dir --target /mnt/disk/vm
sudo virsh pool-build vmdisk
sudo virsh pool-start vmdisk
sudo virsh pool-autostart vmdisk
```

New VMs then use `--disk pool=vmdisk,size=16`.

Move the disk of an existing VM:

1. `sudo virsh shutdown <vm>`, then `sudo virsh domblklist <vm>` for the image path.
2. Move the file with `sudo mv` to the new folder.
3. `sudo virsh edit <vm>`: change the path in `<source file='...'/>`.
4. `sudo virsh start <vm>`.

## Remove a VM

Ask first. Show `virsh domblklist <vm>` to the user before:

```
sudo virsh shutdown <vm>
sudo virsh undefine <vm> --nvram                         # keeps the disk images
sudo virsh undefine <vm> --nvram --remove-all-storage    # deletes the disk images too
```
