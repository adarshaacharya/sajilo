// The songs behind the music button on the home page, played by YouTube's own
// player. To add one, add a line: `id` is the part after `v=` in its address.
export interface Song {
  id: string;
  title: string;
  by: string;
  length: string;
}

export const songs: Song[] = [
  { id: "rbBMwI0ef3w", title: "यो नेपाली सिर उचाली", by: "Prakash Shrestha, Lochan Bhattarai", length: "4:55" },
  { id: "jckAVSOjDBs", title: "जाग लम्क चमक हे", by: "Rajesh Payal Rai, Ram Krishna", length: "4:17" },
  { id: "kfnpQX94NOY", title: "गाउँछ गीत नेपाली", by: "Ananda Karki, Kunti Moktan, Raju Lama", length: "5:16" },
];
