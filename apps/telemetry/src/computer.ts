/**
 * What the telemetry endpoint keeps of a computer's specs.
 *
 * The specs arrive on their own, without the install id the daily count uses,
 * and are only ever added to a count. Every field is checked here whatever the
 * app sent: a value that is too long, has unexpected characters or is out of
 * range is dropped, and the rest is still counted.
 */

export type ComputerSpecs = {
  system: string;
  model: string;
  processor: string;
  /** 0 when unknown, like `ramGb`. */
  cores: number;
  graphics: string;
  ramGb: number;
  freeDisk: string;
};

const MAX_NAME = 64;
/** Room for a laptop's two graphics cards. */
const MAX_GRAPHICS = 130;
const MAX_CORES = 512;
const MAX_RAM_GB = 4_096;
const FREE_DISK = ["under-5", "5-20", "20-50", "over-50"];
// Plain letters, digits and the punctuation product names use. No colon, so
// neither a MAC nor an IPv6 address fits.
const NAME_PATTERN = /^[A-Za-z0-9][A-Za-z0-9 ()@.,+/_#&-]*$/;
// Shapes that name one computer rather than a kind of computer: a hardware
// uuid, a MAC address with dashes, an IPv4 address.
const IDENTIFIER_PATTERN =
  /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|\b[0-9a-f]{2}(?:-[0-9a-f]{2}){5}\b|\b\d{1,3}(?:\.\d{1,3}){3}\b/i;

function name(value: unknown, limit = MAX_NAME): string {
  return typeof value === "string" &&
    value.length <= limit &&
    NAME_PATTERN.test(value) &&
    !IDENTIFIER_PATTERN.test(value)
    ? value
    : "";
}

function count(value: unknown, limit: number): number {
  return Number.isInteger(value) && (value as number) >= 1 && (value as number) <= limit
    ? (value as number)
    : 0;
}

/** The specs worth keeping, or `null` when nothing usable was sent. */
export function computerSpecs(payload: Record<string, unknown>): ComputerSpecs | null {
  const specs: ComputerSpecs = {
    system: name(payload.system),
    model: name(payload.model),
    processor: name(payload.processor),
    cores: count(payload.cores, MAX_CORES),
    graphics: name(payload.graphics, MAX_GRAPHICS),
    ramGb: count(payload.ramGb, MAX_RAM_GB),
    freeDisk: FREE_DISK.find((range) => range === payload.freeDisk) ?? "",
  };
  return Object.values(specs).some(Boolean) ? specs : null;
}

/** The UTC month, which is all that is kept of when the specs arrived. */
export function utcMonth(now = Date.now()): string {
  return new Date(now).toISOString().slice(0, 7);
}
