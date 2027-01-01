// The measure of the trial: of all the lines `expected,given`, how many agree. Both agents hold this file, and each runs its own.
export const score = (answers) => {
  const lines = answers.trim().split("\n").map((line) => line.split(","));
  return (lines.filter(([expected, given]) => expected === given).length / lines.length).toFixed(2);
};
