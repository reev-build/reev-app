const w = agent("w");
const items: string[] = ["a", "b"];
const rs = await Promise.all(items.map(async (it: string) => w.ask("review " + it)));
return rs;
