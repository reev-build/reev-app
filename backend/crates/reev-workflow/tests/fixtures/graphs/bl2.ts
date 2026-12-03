const w = agent("w");
const n: number = 3;
for (let i = 0; i < n; i++) {
  if (i > 1) {
    await w.ask("late " + i);
  }
  await w.ask("always " + i);
}
return "done";
