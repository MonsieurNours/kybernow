// Ce que l'icône montre, calculé par server/tray/view (Rust), le même code que
// sous Windows et Linux. Texte JSON à l'aller et au retour ; chaque texte reçu
// se rend par kn_station_free. Nul : entrée illisible.
#pragma once

char *kn_station_view(const char *input);
char *kn_station_command(const char *message);
char *kn_station_texts(const char *lang);
void kn_station_free(char *text);
