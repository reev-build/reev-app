const w = agent("w");
const n: number = 3;
await w.ask("before");
if (n > 2) {
  await w.ask("big");
}
await w.ask("after");
return "done";
