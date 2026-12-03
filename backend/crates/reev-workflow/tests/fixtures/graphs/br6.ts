const w = agent("w");
const first = await w.ask("go");
if (first === "a") {
  await w.ask("A");
} else if (first === "b") {
  await w.ask("B");
} else {
  await w.ask("C");
}
return "done";
