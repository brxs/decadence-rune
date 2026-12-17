
export function net_sleep_ms(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
