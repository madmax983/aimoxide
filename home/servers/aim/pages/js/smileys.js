// Smiley codes. The first code of each is the one the toolbar inserts.

export const SMILEYS = [
  { name: 'smile', label: 'Smile', codes: [':-)', ':)', '=)'] },
  { name: 'frown', label: 'Frown', codes: [':-(', ':(', '=('] },
  { name: 'wink', label: 'Wink', codes: [';-)', ';)'] },
  { name: 'tongue', label: 'Sticking tongue out', codes: [':-P', ':-p', ':P', ':p'] },
  { name: 'surprise', label: 'Surprised', codes: ['=-O', '=-o', ':-O', ':-o', ':O', ':o'] },
  { name: 'kiss', label: 'Kiss', codes: [':-*', ':*'] },
  { name: 'yell', label: 'Yelling', codes: ['>:o', '>:O', '>:-o', '>:-O'] },
  { name: 'cool', label: 'Cool', codes: ['8-)', 'B-)'] },
  { name: 'money', label: 'Money mouth', codes: [':-$', ':$'] },
  { name: 'oops', label: 'Foot in mouth', codes: [':-!'] },
  { name: 'blush', label: 'Embarrassed', codes: [':-['] },
  { name: 'angel', label: 'Innocent', codes: ['O:-)', 'o:-)', 'O:)'] },
  { name: 'think', label: 'Undecided', codes: [':-\\', ':-/', ':\\', ':/'] },
  { name: 'cry', label: 'Crying', codes: [":'(", ":'-("] },
  { name: 'zip', label: 'Lips are sealed', codes: [':-X', ':-x'] },
  { name: 'grin', label: 'Laughing', codes: [':-D', ':D', '=D'] },
  { name: 'heart', label: 'Heart', codes: ['<3'] },
  { name: 'crab', label: 'Crab', codes: ['V.v.V'] },
];

/** Every code with its smiley, longest first, so `>:o` wins over `:o`. */
export const CODES = SMILEYS.flatMap((smiley) => smiley.codes.map((code) => ({ code, smiley }))).sort(
  (a, b) => b.code.length - a.code.length,
);
