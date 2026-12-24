package shop;

import jakarta.validation.constraints.NotBlank;

public record OrderRequest(@NotBlank String name) {
}
