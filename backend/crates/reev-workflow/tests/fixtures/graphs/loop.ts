const researcher = agent("researcher");
for (const topic of ["a", "b", "c"]) {
  await researcher.ask(`research ${topic}`);
}
report({ done: true });
