import type {
  IDataObject,
  IHookFunctions,
  INodeType,
  INodeTypeDescription,
  IWebhookFunctions,
  IWebhookResponseData,
} from "n8n-workflow";

import { firstTime, halfOf, join, verify, secretFromText } from "../../src/abante";

/**
 * Ab ante Trigger — what was PREPARED for someone (notices, solicitations), pushed by the consumer.
 *
 * Activating the workflow subscribes (REST Hooks, the conventional door's `key/attach`) with this webhook as the
 * endpoint; deactivating it unsubscribes. Every push is verified as received with the secret said at attachment, and
 * emitted once even when sent again after a cut. A push that does not verify is answered 401 and emits nothing.
 */
export class AbAnteTrigger implements INodeType {
  description: INodeTypeDescription = {
    displayName: "Ab ante Trigger",
    name: "abAnteTrigger",
    icon: "fa:hand-paper",
    group: ["trigger"],
    version: 1,
    description: "Receives what a consumer of ad hoc & ab ante prepared for someone: notices and solicitations.",
    defaults: { name: "Ab ante Trigger" },
    inputs: [],
    outputs: ["main"],
    credentials: [{ name: "adHocAbAnteApi", required: true }],
    webhooks: [{ name: "default", httpMethod: "POST", responseMode: "onReceived", path: "ab-ante" }],
    properties: [
      {
        displayName: "Spaces",
        name: "spaces",
        type: "string",
        default: "board.solicitation",
        description: "Comma-separated spaces (or genres) this trigger reads.",
      },
    ],
  };

  webhookMethods = {
    default: {
      async checkExists(this: IHookFunctions): Promise<boolean> {
        return Boolean(this.getWorkflowStaticData("node").attachment);
      },
      async create(this: IHookFunctions): Promise<boolean> {
        const cred = (await this.getCredentials("adHocAbAnteApi")) as { base: string; key: string };
        const spaces = String(this.getNodeParameter("spaces")).split(",").map((s) => s.trim()).filter(Boolean);
        const answer = (await this.helpers.httpRequest({
          method: "POST",
          url: join(cred.base, "key/attach"),
          headers: { "x-ab-ante-key": cred.key },
          body: { platform: "n8n", endpoint: this.getNodeWebhookUrl("default"), spaces, ab_ante: "push", ad_hoc: "pull" },
          json: true,
        })) as IDataObject;
        const data = this.getWorkflowStaticData("node");
        data.attachment = answer.attachment;
        data.secret = answer.secret;
        data.seen = [];
        // The workflow's Ad hoc nodes bring in under this same attachment: one ticket per workflow, not one per node
        // (a ticket reads at least one space, so a node of its own would gather unread messages nobody reads).
        const shared = this.getWorkflowStaticData("global");
        shared.attachment = answer.attachment;
        shared.secret = answer.secret;
        shared.observe = answer.observe ?? null;
        return true;
      },
      async delete(this: IHookFunctions): Promise<boolean> {
        const cred = (await this.getCredentials("adHocAbAnteApi")) as { base: string; key: string };
        const data = this.getWorkflowStaticData("node");
        const ticket = String(data.attachment ?? "").split("/").slice(1).join("/");
        if (ticket) {
          await this.helpers.httpRequest({
            method: "POST",
            url: join(cred.base, "key/detach"),
            headers: { "x-ab-ante-key": cred.key },
            body: { ticket },
            json: true,
          });
        }
        delete data.attachment;
        delete data.secret;
        delete data.seen;
        const shared = this.getWorkflowStaticData("global");
        delete shared.attachment;
        delete shared.secret;
        delete shared.observe;
        return true;
      },
    },
  };

  async webhook(this: IWebhookFunctions): Promise<IWebhookResponseData> {
    const req = this.getRequestObject();
    const res = this.getResponseObject();
    const data = this.getWorkflowStaticData("node");
    const header = (n: string): string => {
      const v = req.headers[n];
      return Array.isArray(v) ? (v[0] ?? "") : (v ?? "");
    };
    const raw = (req as { rawBody?: Buffer | string }).rawBody;
    const body = Buffer.isBuffer(raw) ? raw.toString("utf8") : typeof raw === "string" ? raw : JSON.stringify(req.body);
    try {
      verify(secretFromText(String(data.secret ?? "")), header("webhook-id"), header("webhook-timestamp"),
        header("webhook-signature"), body, Math.floor(Date.now() / 1000));
    } catch (e) {
      res.status(401).json({ error: `push refused: ${(e as Error).message}` });
      return { noWebhookResponse: true };
    }
    const seen = (data.seen as string[] | undefined) ?? [];
    data.seen = seen;
    if (!firstTime(seen, header("webhook-id"))) return { workflowData: [] };
    const message = JSON.parse(body) as IDataObject;
    return { workflowData: [[{ json: { ...message, half: halfOf(String(message.kind)) } }]] };
  }
}
