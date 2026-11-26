#version 100

precision mediump float;

varying vec2 fragTexCoord;

uniform sampler2D texture0;
uniform float ambientDarkness;
uniform vec2 textureSize;

void main() {
    vec2 tileCoord = fragTexCoord * textureSize;
    vec2 baseTile = floor(tileCoord - 0.5);
    vec2 blend = fract(tileCoord - 0.5);

    vec4 sample00 = texture2D(texture0, (baseTile + vec2(0.5, 0.5)) / textureSize);
    vec4 sample10 = texture2D(texture0, (baseTile + vec2(1.5, 0.5)) / textureSize);
    vec4 sample01 = texture2D(texture0, (baseTile + vec2(0.5, 1.5)) / textureSize);
    vec4 sample11 = texture2D(texture0, (baseTile + vec2(1.5, 1.5)) / textureSize);

    float w00 = (1.0 - blend.x) * (1.0 - blend.y) * (1.0 - step(0.5, sample00.g));
    float w10 = blend.x * (1.0 - blend.y) * (1.0 - step(0.5, sample10.g));
    float w01 = (1.0 - blend.x) * blend.y * (1.0 - step(0.5, sample01.g));
    float w11 = blend.x * blend.y * (1.0 - step(0.5, sample11.g));
    float totalWeight = w00 + w10 + w01 + w11;

    float brightness = totalWeight > 0.01
        ? (sample00.r * w00 + sample10.r * w10 + sample01.r * w01 + sample11.r * w11) / totalWeight
        : texture2D(texture0, (floor(tileCoord) + vec2(0.5, 0.5)) / textureSize).r;

    gl_FragColor = vec4(0.0, 0.0, 0.0, max(ambientDarkness - brightness, 0.0));
}
