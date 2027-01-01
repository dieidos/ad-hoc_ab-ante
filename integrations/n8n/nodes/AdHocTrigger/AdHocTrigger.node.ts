import type { IDataObject, INodeType, INodeTypeDescription, IPollFunctions, INodeExecutionData } from "n8n-workflow";

import { join, signedHeaders } from "../../src/abante";

/**
 * Ad hoc Trigger — what is SITUATED: the statements that crossed to the collective, read by polling (the drawing's
 * `Pull`). The node subscribes once with the key, then reads behind its cursor; a lapsed cursor (410 READ_LAPSED)
 * starts again from null, and the loss is said in the output, never skipped in silence.
 */
export class AdHocTrigger implements INodeType {
  description: INodeTypeDescription = {
    displayName: "Ad hoc Trigger",
    name: "adHocTrigger",
    icon: "fa:pen",
    group: ["trigger"],
    version: 1,
    description: "Reads what crossed to a consumer's collective: statements, by polling.",
    defaults: { name: "Ad hoc Trigger" },
    polling: true,
    inputs: [],
    outputs: ["main"],
    credentials: [{ name: "adHocAbAnteApi", required: true }],
    properties: [
      {
        displayName: "Spaces",
        name: "spaces",
        type: "string",
        default: "board.effect",
        description: "Comma-separated spaces (or genres) this trigger reads.",
      },
    ],
  };

  async poll(this: IPollFunctions): Promise<INodeExecutionData[][] | null> {
    const cred = (await this.getCredentials("adHocAbAnteApi")) as { base: string; key: string };
    const data = this.getWorkflowStaticData("node");
    if (!data.attachment) {
      const spaces = String(this.getNodeParameter("spaces")).split(",").map((s) => s.trim()).filter(Boolean);
      const answer = (await this.helpers.httpRequest({
        method: "POST",
        url: join(cred.base, "key/attach"),
        headers: { "x-ab-ante-key": cred.key },
        body: { platform: "n8n", endpoint: null, spaces, ab_ante: "pull", ad_hoc: "pull" },
        json: true,
      })) as IDataObject;
      data.attachment = answer.attachment;
      data.secret = answer.secret;
      data.cursor = null;
    }
    // The signed body names the half and the cursor, both always there; the ticket rides in the header alone.
    const body = JSON.stringify({ half: "ad_hoc", cursor: data.cursor ?? null });
    const now = Math.floor(Date.now() / 1000);
    let answer: IDataObject;
    try {
      answer = (await this.helpers.httpRequest({
        method: "POST",
        url: join(cred.base, "read"),
        headers: signedHeaders(String(data.attachment), String(data.secret), body, now),
        body,
        json: false,
      })) as IDataObject;
    } catch (e) {
      const status = (e as { httpCode?: string; statusCode?: number }).statusCode ?? Number((e as { httpCode?: string }).httpCode);
      if (status === 410) {
        data.cursor = null;
        return [[{ json: { lapsed: true, note: "the consumer no longer keeps what came after the cursor" } }]];
      }
      throw e;
    }
    const parsed = typeof answer === "string" ? (JSON.parse(answer) as IDataObject) : answer;
    const page = JSON.parse(String(parsed.page)) as { messages: IDataObject[]; cursor: string };
    data.cursor = page.cursor;
    if (!page.messages.length) return null;
    return [page.messages.map((m) => ({ json: { ...m, half: "ad_hoc" } }))];
  }
}
