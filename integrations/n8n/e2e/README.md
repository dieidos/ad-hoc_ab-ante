# The n8n nodes, end to end

A local trial, never a deployment: the official `n8nio/n8n` image, these nodes mounted as a custom extension (their
types are then `CUSTOM.abAnteTrigger`, `CUSTOM.adHoc`), driven by n8n's command line — no owner account, no UI —
against a consumer that serves the conventional door of `spec/12`.

1. Build the nodes here: `npm install && npx tsc` (`dist/` is ignored).
2. Start a consumer and have its authority issue an attachment key. Its addresses and its key stay outside this
   repository (A31): write the credential file where the consumer's own trial lives, from this shape —
   `[{"id": "benchCred0000001", "name": "bench", "type": "adHocAbAnteApi", "data": {"base": "<the consumer's base
   as the container reaches it>", "key": "<consumer>/<key>"}}]`.
3. On n8n 3.5.8, start once with a fresh encryption key, wait for readiness and shut down before importing.
   Keep the same private data directory and encryption key for all commands. A fresh database can otherwise
   refuse the credential import with “No active encryption key found”.
   Run the image with the compiled `dist` directory mounted as the extension, `workflow.json` and the credential file mounted beside,
   and this command: `n8n import:credentials --input=<credential file> && n8n import:workflow
   --input=<workflow.json> && n8n publish:workflow --id=sortieE2E0000001; n8n start`. Set `N8N_CUSTOM_EXTENSIONS`
   to the mounted extension directory, and `N8N_WEBHOOK_URL` to the address the consumer pushes to.
4. On activation the trigger subscribes by the key (REST Hooks). Offer a solicitation to the consumer and relieve its
   outbox: the trigger receives the push, verified; the workflow replies `yes` and observes, in the name of the person
   the token stands for, under the trigger's own attachment (one ticket per workflow).

A forged push is answered 401 and runs nothing; a reply the consumer does not let a tool give is refused by its name.
