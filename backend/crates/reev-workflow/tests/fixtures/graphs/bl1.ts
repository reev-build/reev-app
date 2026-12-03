const w = agent("w");
const n: number = 3;
for (let i = 0; i < n; i++) {
  const r = await w.ask("round " + i);
  if (r) {
    await w.ask("extra " + i);
  }
}
return "done";
