/** The options of a Select from a table of names. */
export const optionsOf = (names: Record<string, string>) =>
  Object.entries(names).map(([value, label]) => ({ value, label }));

/** The options of a Select or Combobox from plain words. */
export const wordsOf = (words: string[]) => words.map((word) => ({ value: word, label: word }));
