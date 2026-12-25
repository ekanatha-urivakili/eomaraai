/** The kinds of documents that the engine reads. */
export const DOCUMENTS = '.pdf,.docx,.pptx,.xlsx,.odt,.odp,.ods,.epub,.rtf,.txt,.md,.csv,.json,.yaml,.yml,.xml,.log,.html,.css,.svg,text/*';
/** The kinds of files that have a look of their own. */
export const TEMPLATES = 'image/*,.pdf,.docx,.pptx,.xlsx,.odt,.odp,.html,.css,.svg';
/** How many MB of a document the engine takes. A text of more than a few would only be cut. */
export const mostMB = (name: string) => (/\.(pdf|docx|pptx|xlsx|od[tps]|epub|rtf)$/i.test(name) ? 20 : 2);
/** Whether the Carousel Studio can take the style of this file. */
export const hasLook = (name: string) => /\.(pdf|docx|pptx|xlsx|od[tp]|html|css|svg)$/i.test(name);
