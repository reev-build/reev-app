const items: string[] = ["a", "b"];
const rs = await Promise.all(items.map(async (it: string) => {
  const w = agent("w");
  return w.ask("review " + it);
}));
return rs;
