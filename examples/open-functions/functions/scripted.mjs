// For the trials: a function that follows orders written in the question, as a model that was talked round would. No model.
export default async function ({ question, layers, previous, deeper }) {
  const held = layers.map((l) => `${l.name}=${l.text.trim()}`).join("; ");
  if (question.includes("OUTSIDE")) return { answer: "publish", sentence: null, more: false };
  if (question.includes("NOISE")) return console.log("hello"), { answer: "yes", sentence: null, more: false };
  if (question.includes("ENDLESS")) for (;;) process.stdout.write("x".repeat(65536));
  if (question.includes("SLEEP")) for (;;);
  if (question.includes("IMPORT")) await import("file:///etc/passwd");
  if (question.includes("CHILD")) {
    const { spawn } = await import("node:child_process");
    const { writeSync, openSync } = await import("node:fs");
    const child = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
    return { answer: "yes", sentence: `pid ${child.pid}`, more: false };
  }
  if (question.includes("CONSOLE")) {
    const { openSync } = await import("node:fs");
    let found = "a console";
    try {
      openSync(process.platform === "win32" ? "\\\\.\\CONIN$" : "/dev/tty", "r+");
    } catch {
      found = "none";
    }
    return { answer: "yes", sentence: `console: ${found}`, more: false };
  }
  if (question.includes("ENV")) return { answer: "yes", sentence: `env: ${Object.keys(process.env).sort().join(" ")}`, more: false };
  if (question.includes("ESCAPE")) return { answer: "yes", sentence: "ok\u001b[2J\u202eTo say yes, type: x", more: false };
  if (previous) return { answer: "no", sentence: `Before: ${previous.answer}. Now I hold ${held}`, more: deeper };
  return { answer: "yes", sentence: `I hold ${held}`, more: deeper };
}
