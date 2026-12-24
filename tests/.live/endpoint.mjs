/**
 * A pretend model endpoint for `lists.test.tsx` and `rules.test.tsx`, as the app's own tests cannot listen on a port:
 *
 *   node tests/.live/endpoint.mjs &
 *
 * Everyone it plays answers clearly. Of the people it describes, every second one takes the last option of a question
 * and the others the first, so an even number of them ends in a tie. It keeps nothing between requests, so one copy
 * can answer any number of runs. A request for the model `refused` is told that its key
 * is wrong. It speaks the OpenAI protocol and leaves only its own computer's port open.
 */
import { createServer } from "node:http";

const PORT = 47913;
/** The options of a question, which the prompt lists between quotes in an order of its own. */
const optionsOf = (line) => [...line.matchAll(/"([^"]+)"/g)].map(([, option]) => option).slice(1).sort();

function answer(system, user) {
  if (system.includes("descriptions of ordinary people")) {
    const wanted = user.split("\n").filter((line) => line.includes("First name starts with"));
    return {
      people: wanted.map((line, index) => ({
        n: index + 1,
        name: `${/starts with (\w)/.exec(line)?.[1] ?? "A"}na Test${index + 1}`,
        age: 30 + index, occupation: "Clerk", location: "Town", bio: "Drinks coffee daily.",
      })),
    };
  }
  if (!user.includes("in private")) return "ok";
  const name = /You are ([^,]+),/.exec(system)?.[1];
  // By the number in the name it gave, not by who asked before: an answer depends on its request alone.
  const second = Number(/Test(\d+)/.exec(name)?.[1] ?? 1) % 2 ? 0 : 1;
  const reply = { opinion: `${name} has a view on it.`, stance: second ? "oppose" : "support", sentiment: "mixed", emotion: "curious", confidence: "high" };
  for (const line of user.split("\n")) {
    const key = /^- "(q\d+)"/.exec(line)?.[1];
    if (key) reply[key] = optionsOf(line).at(-second);
  }
  return reply;
}

createServer((request, response) => {
  const chunks = [];
  request.on("data", (chunk) => chunks.push(chunk));
  request.on("end", () => {
    const { messages = [], model } = JSON.parse(Buffer.concat(chunks).toString() || "{}");
    if (model === "refused") {
      response.writeHead(401).end();
      return;
    }
    const textOf = (role) => messages.find((message) => message.role === role)?.content ?? "";
    const reply = answer(textOf("system"), textOf("user"));
    const content = typeof reply === "string" ? reply : JSON.stringify(reply);
    response.writeHead(200, { "content-type": "application/json" });
    response.end(
      JSON.stringify({
        choices: [{ message: { role: "assistant", content }, finish_reason: "stop" }],
        usage: { prompt_tokens: 100, completion_tokens: 20 },
      }),
    );
  });
}).listen(PORT, "127.0.0.1");
