import { useSettings } from "../../../shared/context/settings-context";
import { usePersistedString } from "../../../shared/lib/persisted";
import { usePlaces } from "../../../shared/lib/places";

const DISTRICT_KEY = "directoryDistrict";

/** The district last looked at; before that, the one weather is shown for. */
export function useDistrict(): [string, (district: string) => void] {
  const { modules } = useSettings();
  const places = usePlaces();
  const [saved, save] = usePersistedString(DISTRICT_KEY);
  const home = places.find((place) => place.id === modules.weatherPins[0]);
  return [saved ?? home?.district ?? "Kathmandu", save];
}
