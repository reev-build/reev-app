const w = agent("w");
const n: number = 3;
if (n > 2) {
  await w.ask("big");
}
return "done";
