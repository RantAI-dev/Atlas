import { useNavigate } from "@tanstack/react-router";
import {
  ButtonLink,
  Choices,
  Empty,
  Form,
  FormActions,
  FormSection,
  Loaded,
  Screen,
  TextField,
} from "../../ui";
import { type Image, useCreateVm, useImages } from "./queries";

export function CreateVmPage() {
  const images = useImages();
  return (
    <Screen title="Create a VM" crumb="Create" parent={{ to: "/vms", label: "Virtual machines" }}>
      <Loaded query={images} what="The images">
        {([first, ...others]) =>
          first === undefined ? (
            <Empty title="There is nothing to start from">
              A VM is made from a ready-made Linux image, and this server has none yet. An
              administrator adds one on the server with{" "}
              <code className="font-mono text-note">atlasd image</code>.
            </Empty>
          ) : (
            <CreateVmForm images={[first, ...others]} />
          )
        }
      </Loaded>
    </Screen>
  );
}

const choiceOf = (image: Image) => ({
  value: image.id,
  label: image.name,
  note: `Smallest disk ${image.diskGib} GiB`,
});

function CreateVmForm({ images: [first, ...others] }: { images: [Image, ...Image[]] }) {
  const create = useCreateVm();
  const navigate = useNavigate();
  return (
    <Form
      action={create}
      failed="The VM was not created"
      input={(text) => ({
        name: text("name"),
        imageId: text("imageId"),
        cpus: Number(text("cpus")),
        memoryMib: Math.round(Number(text("memoryMib")) * 1024),
        diskGib: Number(text("diskGib")),
        userName: text("userName"),
        password: text("password"),
      })}
      onDone={() => navigate({ to: "/vms" })}
    >
      <TextField
        label="Name"
        name="name"
        hint="Also the host name inside. Small letters, digits and hyphens."
      />
      <FormSection title="Start from">
        <Choices
          label="Start from"
          name="imageId"
          of={[choiceOf(first), ...others.map(choiceOf)]}
        />
      </FormSection>
      <FormSection title="Size" columns={3}>
        <TextField label="CPUs" name="cpus" type="number" defaultValue="2" />
        <TextField label="Memory" name="memoryMib" type="number" defaultValue="4" unit="GiB" />
        <TextField label="Disk" name="diskGib" type="number" defaultValue="20" unit="GiB" />
      </FormSection>
      <FormSection
        title="Signing in to the VM"
        hint="You need these on the VM's screen. Atlas does not show the password again."
        columns={2}
      >
        <TextField label="User name" name="userName" />
        <TextField
          label="Password"
          name="password"
          type="password"
          autoComplete="new-password"
          hint="At least 8 characters"
        />
      </FormSection>
      <FormActions submit="Create VM">
        <ButtonLink to="/vms" look="quiet">
          Cancel
        </ButtonLink>
      </FormActions>
    </Form>
  );
}
