const w = agent("w");
for (const a of ["x", "y", "z"]) {
  await w.ask(`q ${a}`);
  await w.ask(`verify ${a}`);
}
