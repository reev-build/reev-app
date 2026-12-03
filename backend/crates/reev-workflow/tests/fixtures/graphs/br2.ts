const w = agent("w");
const first = await w.ask("go");
if (first) {
  await w.ask("yes arm");
} else {
  await w.ask("no arm");
}
return "done";
