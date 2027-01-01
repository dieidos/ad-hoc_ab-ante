// Decode only after the webhook condition checked the original text.
function protocolMessage(raw) {
  if (typeof raw !== "string") throw Error("original body required");
  const message = JSON.parse(raw);
  if (!message || message.spec !== "ad-hoc-ab-ante-http/1" ||
      !["notice", "solicitation"].includes(message.kind)) throw Error("unexpected message");
  return message;
}
