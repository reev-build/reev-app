const w = agent("w");
let flag = false;
try { flag = await w.ask("go?"); } catch {}
if (flag) { await w.ask("branch"); }
await w.ask("always");
return "done";
