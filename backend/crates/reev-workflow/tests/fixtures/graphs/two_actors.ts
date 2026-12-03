const a = agent("planner");
const b = agent("builder");
const plan = await a.ask("plan it");
const made = await b.ask("build " + plan);
return made;
