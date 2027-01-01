import type { IDataObject, IExecuteFunctions, INodeExecutionData, INodeType, INodeTypeDescription } from "n8n-workflow";

import { askBody, join, observationBody, observationUrl, replyBody, signedHeaders } from "../../src/abante";

/**
 * Ad hoc — what a workflow BRINGS IN: a reply to a solicitation (accept · decline · cancel, a value of its expected
 * list), a person's request (`raised_hand`), which opens nothing until they confirm it in the consumer, or an
 * observation — codes only, sent where the consumer said at attachment it takes them (A204).
 *
 * A reply and a request are `dictated`: a tool relays a person's words, it never signs for them. An observation is
 * `generated`. Each item carries its own id; the consumer records the same id once.
 */
export class AdHoc implements INodeType {
  description: INodeTypeDescription = {
    displayName: "Ad hoc",
    name: "adHoc",
    icon: "fa:reply",
    group: ["output"],
    version: 1,
    description: "Replies to a solicitation, relays a person's request, or reports an observation, to a consumer of ad hoc & ab ante.",
    defaults: { name: "Ad hoc" },
    inputs: ["main"],
    outputs: ["main"],
    credentials: [{ name: "adHocAbAnteApi", required: true }],
    properties: [
      {
        displayName: "Operation",
        name: "operation",
        type: "options",
        noDataExpression: true,
        options: [
          { name: "Reply", value: "reply", description: "Answer a solicitation with the token it carried" },
          { name: "Ask", value: "ask", description: "Relay a person's raised hand" },
          { name: "Observe", value: "observe", description: "Report what a tool did, as codes, for the person it acted for" },
        ],
        default: "reply",
      },
      { displayName: "Solicitation", name: "solicitation", type: "string", default: "={{$json.id}}", displayOptions: { show: { operation: ["reply"] } } },
      { displayName: "Answer Token", name: "answer", type: "string", default: "={{$json.answer}}", displayOptions: { show: { operation: ["reply"] } } },
      {
        displayName: "Outcome",
        name: "outcome",
        type: "options",
        options: [
          { name: "Accept", value: "accept" },
          { name: "Decline", value: "decline" },
          { name: "Cancel", value: "cancel" },
        ],
        default: "accept",
        displayOptions: { show: { operation: ["reply"] } },
      },
      { displayName: "Value", name: "expected", type: "string", default: "", description: "One value of the solicitation's expected list (accept only)", displayOptions: { show: { operation: ["reply"] } } },
      { displayName: "Space", name: "space", type: "string", default: "={{$json.space}}", displayOptions: { show: { operation: ["ask", "observe"] } } },
      {
        displayName: "Codes",
        name: "codes",
        type: "json",
        default: "{}",
        description:
          "Codes only, of the consumer's profile — e.g. person (the token or handle it gave), channel, tool, status. " +
          "On a reply: only the keys the solicitation names, each within its bound; {} for none",
        displayOptions: { show: { operation: ["observe", "ask", "reply"] } },
      },
      { displayName: "Item ID", name: "itemId", type: "string", default: "={{$execution.id}}-{{$itemIndex}}", description: "Kept by the consumer: the same id is recorded once" },
    ],
  };

  async execute(this: IExecuteFunctions): Promise<INodeExecutionData[][]> {
    const cred = (await this.getCredentials("adHocAbAnteApi")) as { base: string; key: string };
    // The workflow's own trigger attachment when there is one (one ticket per workflow); else this node's own.
    const shared = this.getWorkflowStaticData("global");
    const data = shared.attachment ? shared : this.getWorkflowStaticData("node");
    if (!data.attachment) {
      const answer = (await this.helpers.httpRequest({
        method: "POST",
        url: join(cred.base, "key/attach"),
        headers: { "x-ab-ante-key": cred.key },
        body: { platform: "n8n", endpoint: null, spaces: ["board.solicitation"], ab_ante: "pull", ad_hoc: "pull" },
        json: true,
      })) as IDataObject;
      data.attachment = answer.attachment;
      data.secret = answer.secret;
      data.observe = answer.observe ?? null;
    }
    const out: INodeExecutionData[] = [];
    for (let i = 0; i < this.getInputData().length; i++) {
      const operation = this.getNodeParameter("operation", i) as string;
      const id = String(this.getNodeParameter("itemId", i));
      const codesOf = (): Record<string, string> => {
        const raw = this.getNodeParameter("codes", i) as unknown;
        return (typeof raw === "string" ? JSON.parse(raw) : raw) as Record<string, string>;
      };
      const body =
        operation === "observe"
          ? observationBody({ id, space: String(this.getNodeParameter("space", i)), codes: codesOf(), provenance: "generated" })
          : operation === "reply"
          ? replyBody({
              id,
              solicitation: String(this.getNodeParameter("solicitation", i)),
              answer: String(this.getNodeParameter("answer", i)),
              outcome: String(this.getNodeParameter("outcome", i)),
              expected: String(this.getNodeParameter("outcome", i)) === "accept" ? String(this.getNodeParameter("expected", i)) : null,
              codes: codesOf(),
            })
          : askBody({ id, space: String(this.getNodeParameter("space", i)), request: "raised_hand", codes: codesOf() });
      const answer = (await this.helpers.httpRequest({
        method: "POST",
        url: operation === "observe" ? observationUrl(cred.base, data.observe) : join(cred.base, operation),
        headers: signedHeaders(String(data.attachment), String(data.secret), body, Math.floor(Date.now() / 1000)),
        body,
        json: false,
      })) as unknown;
      out.push({ json: (typeof answer === "string" ? JSON.parse(answer) : answer) as IDataObject });
    }
    return [out];
  }
}
