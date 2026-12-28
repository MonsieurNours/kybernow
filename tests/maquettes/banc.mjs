#!/usr/bin/env node
import {commande} from './moteur/commandes.mjs';
process.exitCode=await commande(process.argv.slice(2));
