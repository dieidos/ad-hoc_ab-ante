import type { ICredentialType, INodeProperties } from "n8n-workflow";

/** The consumer's gate and the key its authority issued — nothing else is needed to subscribe (spec/12). */
export class AdHocAbAnteApi implements ICredentialType {
  name = "adHocAbAnteApi";

  displayName = "Ad hoc & Ab ante API";

  documentationUrl = "https://github.com/dieidos/ad-hoc_ab-ante/blob/main/spec/12-http-binding.md";

  properties: INodeProperties[] = [
    {
      displayName: "Base URL",
      name: "base",
      type: "string",
      default: "",
      placeholder: "https://consumer.example/api/zdr/sortie",
      description: "The consumer's conventional door (spec/12): key/attach, key/detach, read, reply and ask live under it.",
    },
    {
      displayName: "Key",
      name: "key",
      type: "string",
      typeOptions: { password: true },
      default: "",
      placeholder: "<consumer>/dk_…",
      description: "The key the consumer's authority issued. Revoking it detaches everything it attached.",
    },
  ];
}
