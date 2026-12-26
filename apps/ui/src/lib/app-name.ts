/** What the app is called. Its name is only written in the configuration of the installers (docs/specs/app-name.md). */

import { productName } from '../../../desktop/tauri.conf.json' with { type: 'json' };

export const APP_NAME: string = productName;
