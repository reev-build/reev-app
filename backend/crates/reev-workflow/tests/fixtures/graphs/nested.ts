const w = agent("w");
for (const a of ["x", "y"]) {
  for (const b of ["1", "2"]) {
    await w.ask(`${a}${b}`);
  }
}
