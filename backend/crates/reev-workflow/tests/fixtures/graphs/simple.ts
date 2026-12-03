const reviewer = agent("reviewer");
const note = await reviewer.ask("Review the README");
report({ note });
return note;
