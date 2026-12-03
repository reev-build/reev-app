const a = agent("x");
let r;
try {
  await a.ask("go");
  r = await a.ask("approved arm");
} catch (e) {
  r = "denied";
}
return r;
