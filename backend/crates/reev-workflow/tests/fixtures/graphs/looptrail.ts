const w = agent("w");
for (const a of ["x", "y"]) {
  await w.ask(`q ${a}`);
}
await w.ask("done");
