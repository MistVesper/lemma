import { app } from "electron";

import { common as enCommon } from "../../web/src/i18n/locales/en.json";
import { common as zhCommon } from "../../web/src/i18n/locales/zh.json";

const EN = { language: "en", common: enCommon };
const ZH = { language: "zh-CN", common: zhCommon };

/** The client strings in the system language, for UI outside the app page. */
export const systemMessages = () =>
    app.getLocale().startsWith("zh") ? ZH : EN;
