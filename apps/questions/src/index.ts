import { answer, type Environment, tidy } from "./store";

export default {
  fetch: (request, env) => answer(request, env),
  scheduled: (_event, env) => tidy(env),
} satisfies ExportedHandler<Environment>;
