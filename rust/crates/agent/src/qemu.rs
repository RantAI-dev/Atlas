//! The arguments of QEMU, one line, read by `atlas-vm@.service` from `qemu.args`.
//!
//! Every value in them is checked by `vm::validate` first, and none of them contains a space, so
//! the shell that reads the line splits it exactly here. The paths are relative to the VM's
//! folder, which is the unit's working directory.

use crate::vm::VmSpec;

pub(crate) fn args(vm: &VmSpec) -> String {
    format!(
        "-name {name} -uuid {id} -nodefaults -no-user-config \
         -machine q35,accel=kvm,vmport=off \
         -cpu qemu64,svm=off,vmx=off,cx16=on,lahf-lm=on,popcnt=on,sse4.1=on,sse4.2=on,ssse3=on,aes=on,enforce=on \
         -smp {cpus} -m {memory_mib} -display none -vga std \
         -sandbox on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny \
         -chardev socket,id=qmp,path=qmp.sock,server=on,wait=off \
         -mon chardev=qmp,mode=control \
         -chardev null,id=ser -serial chardev:ser \
         -blockdev driver=file,filename=disk.raw,node-name=disk-file,discard=unmap,cache.direct=on \
         -blockdev driver=raw,file=disk-file,node-name=disk,discard=unmap \
         -device virtio-blk-pci,drive=disk,bootindex=1 \
         -blockdev driver=file,filename=seed.iso,node-name=seed-file,read-only=on \
         -blockdev driver=raw,file=seed-file,node-name=seed,read-only=on \
         -device virtio-blk-pci,drive=seed \
         -device virtio-rng-pci",
        name = vm.name,
        id = vm.id,
        cpus = vm.cpus,
        memory_mib = vm.memory_mib,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::validate;
    use agent_protocol::DesiredVm;

    fn vm() -> VmSpec {
        validate(&DesiredVm {
            id: "11111111-1111-1111-1111-111111111111".to_owned(),
            generation: 1,
            name: "vm-one".to_owned(),
            cpus: 2,
            memory_mib: 1024,
            disk_gib: 3,
            image_id: "22222222-2222-2222-2222-222222222222".to_owned(),
            user_name: "raka".to_owned(),
            password_hash: "$6$salt$hash".to_owned(),
        })
        .unwrap()
    }

    #[test]
    fn the_arguments_are_the_tried_ones_with_the_values_of_the_vm() {
        // The expected line in pieces, each a group of the arguments, in order.
        let expected = [
            "-name vm-one -uuid 11111111-1111-1111-1111-111111111111 -nodefaults -no-user-config",
            "-machine q35,accel=kvm,vmport=off",
            "-cpu qemu64,svm=off,vmx=off,cx16=on,lahf-lm=on,popcnt=on,sse4.1=on,sse4.2=on,ssse3=on,aes=on,enforce=on",
            "-smp 2 -m 1024 -display none -vga std",
            "-sandbox on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
            "-chardev socket,id=qmp,path=qmp.sock,server=on,wait=off",
            "-mon chardev=qmp,mode=control -chardev null,id=ser -serial chardev:ser",
            "-blockdev driver=file,filename=disk.raw,node-name=disk-file,discard=unmap,cache.direct=on",
            "-blockdev driver=raw,file=disk-file,node-name=disk,discard=unmap",
            "-device virtio-blk-pci,drive=disk,bootindex=1",
            "-blockdev driver=file,filename=seed.iso,node-name=seed-file,read-only=on",
            "-blockdev driver=raw,file=seed-file,node-name=seed,read-only=on",
            "-device virtio-blk-pci,drive=seed -device virtio-rng-pci",
        ]
        .join(" ");
        assert_eq!(args(&vm()), expected);
    }

    #[test]
    fn no_value_contains_a_space() {
        let line = args(&vm());
        assert!(
            !line.contains("  "),
            "arguments are separated by single spaces"
        );
        assert_eq!(line.trim(), line);
        for token in line.split(' ') {
            assert!(!token.is_empty());
            assert!(!token.contains('\t'));
        }
    }
}
