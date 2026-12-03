const w = agent("w");
const items: string[] = ["a", "b"];
const rs = await Promise.all(items.map(async (it: string) => {
  const r = await w.ask("first " + it);
  if (r) {
    return w.ask("second " + it);
  }
  return r;
}));
return rs;
