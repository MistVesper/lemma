import { app } from "electron";

import {
    common as enCommon,
    provider as enProvider,
} from "../../web/src/i18n/locales/en.json";
import {
    common as zhCommon,
    provider as zhProvider,
} from "../../web/src/i18n/locales/zh.json";

const EN = { language: "en", common: enCommon, provider: enProvider };
const ZH = { language: "zh-CN", common: zhCommon, provider: zhProvider };

/** The client strings in the system language, for UI outside the app page. */
export const systemMessages = () =>
    app.getLocale().startsWith("zh") ? ZH : EN;
