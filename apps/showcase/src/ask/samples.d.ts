/** The parts of `../data/scenes.json` the assistant can be asked for; see
 * `vite.ask.config.ts`. */
declare module "virtual:samples" {
  const samples: Record<string, unknown>;
  export default samples;
}
