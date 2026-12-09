using System;
using System.Collections.Generic;
using System.Linq;
using Mono.Cecil;
using Mono.Cecil.Cil;

namespace LphantCli
{
    /// <summary>
    /// Recovers the obfuscated kernel API without relying on Dotfuscator names:
    ///
    ///  * session:  unique ctor (T, Stream, Stream, bool) where T : MarshalByRefObject
    ///  * gateway:  T (the CInterfaceGateway equivalent)
    ///  * kernel:   unique type with a static field of type T[]
    ///  * config:   type of the kernel static field exposing c(string)->bool,
    ///              t(string)->ushort, b(string)->string and b(string,object)
    ///  * start:    unique static void() method whose IL loads "INIT_KRN"
    ///  * close:    unique static void() method (not start) that calls the
    ///              config's d() and stops the listeners
    ///
    /// The method is validated against the shipped 3.51 build by `--discover`;
    /// if anything is ambiguous it throws instead of guessing.
    /// </summary>
    internal static class StructuralDiscovery
    {
        public static KernelProfile Discover(string assemblyPath)
        {
            using (AssemblyDefinition assembly = AssemblyDefinition.ReadAssembly(assemblyPath))
            {
                List<TypeDefinition> types = AllTypes(assembly.MainModule).ToList();

                TypeDefinition gateway;
                TypeDefinition session = FindSession(types, out gateway);
                TypeDefinition kernel = FindKernel(types, gateway);
                TypeDefinition config = FindConfig(kernel);
                MethodDefinition start = FindStart(kernel);
                MethodDefinition close = FindClose(kernel, config, start);

                return new KernelProfile
                {
                    KernelType = kernel.Name,
                    GatewayArrayField = FindGatewayField(kernel, gateway).Name,
                    StartMethod = start.Name,
                    CloseMethod = close.Name,
                    SessionType = session.Name,
                    Discovered = true,
                };
            }
        }

        private static IEnumerable<TypeDefinition> AllTypes(ModuleDefinition module)
        {
            foreach (TypeDefinition type in module.Types)
            {
                foreach (TypeDefinition nested in Walk(type))
                {
                    yield return nested;
                }
            }
        }

        private static IEnumerable<TypeDefinition> Walk(TypeDefinition type)
        {
            yield return type;
            foreach (TypeDefinition nested in type.NestedTypes)
            {
                foreach (TypeDefinition child in Walk(nested))
                {
                    yield return child;
                }
            }
        }

        private static TypeDefinition FindSession(List<TypeDefinition> types, out TypeDefinition gateway)
        {
            var matches = new List<KeyValuePair<TypeDefinition, TypeDefinition>>();
            foreach (TypeDefinition type in types)
            {
                foreach (MethodDefinition ctor in type.Methods)
                {
                    if (!ctor.IsConstructor || ctor.IsStatic || ctor.Parameters.Count != 4)
                    {
                        continue;
                    }
                    var p = ctor.Parameters;
                    if (p[1].ParameterType.FullName != "System.IO.Stream" ||
                        p[2].ParameterType.FullName != "System.IO.Stream" ||
                        p[3].ParameterType.FullName != "System.Boolean")
                    {
                        continue;
                    }
                    TypeDefinition candidate = Resolve(types, p[0].ParameterType);
                    if (candidate == null || candidate == type || !IsMarshalByRef(candidate))
                    {
                        continue;
                    }
                    matches.Add(new KeyValuePair<TypeDefinition, TypeDefinition>(type, candidate));
                }
            }

            if (matches.Count != 1)
            {
                throw new InvalidOperationException(
                    "structural discovery: expected one telnet session ctor, found " +
                    matches.Count + " (" + string.Join(", ", matches.Select(m => m.Key.FullName)) + ")");
            }

            gateway = matches[0].Value;
            return matches[0].Key;
        }

        private static TypeDefinition FindKernel(List<TypeDefinition> types, TypeDefinition gateway)
        {
            var matches = new List<KeyValuePair<TypeDefinition, FieldDefinition>>();
            foreach (TypeDefinition type in types)
            {
                foreach (FieldDefinition field in type.Fields)
                {
                    ArrayType array = field.FieldType as ArrayType;
                    if (!field.IsStatic || array == null)
                    {
                        continue;
                    }
                    if (array.ElementType.FullName == gateway.FullName)
                    {
                        matches.Add(new KeyValuePair<TypeDefinition, FieldDefinition>(type, field));
                    }
                }
            }

            if (matches.Count != 1)
            {
                throw new InvalidOperationException(
                    "structural discovery: expected one static " + gateway.Name +
                    "[] field, found " + matches.Count);
            }
            return matches[0].Key;
        }

        private static FieldDefinition FindGatewayField(TypeDefinition kernel, TypeDefinition gateway)
        {
            foreach (FieldDefinition field in kernel.Fields)
            {
                ArrayType array = field.FieldType as ArrayType;
                if (field.IsStatic && array != null && array.ElementType.FullName == gateway.FullName)
                {
                    return field;
                }
            }
            throw new InvalidOperationException("structural discovery: gateway field disappeared");
        }

        private static TypeDefinition FindConfig(TypeDefinition kernel)
        {
            foreach (FieldDefinition field in kernel.Fields)
            {
                if (!field.IsStatic)
                {
                    continue;
                }
                TypeDefinition type = field.FieldType.Resolve();
                if (type == null)
                {
                    continue;
                }
                if (HasMethod(type, "c", "System.Boolean", "System.String") &&
                    HasMethod(type, "t", "System.UInt16", "System.String") &&
                    HasMethod(type, "b", "System.String", "System.String") &&
                    HasMethod(type, "b", "System.Void", "System.String", "System.Object"))
                {
                    return type;
                }
            }
            throw new InvalidOperationException("structural discovery: config type not found");
        }

        private static bool HasMethod(TypeDefinition type, string name, string returnType, params string[] parameters)
        {
            foreach (MethodDefinition method in type.Methods)
            {
                if (method.Name != name || method.ReturnType.FullName != returnType ||
                    method.Parameters.Count != parameters.Length)
                {
                    continue;
                }
                bool ok = true;
                for (int i = 0; i < parameters.Length; i++)
                {
                    if (method.Parameters[i].ParameterType.FullName != parameters[i])
                    {
                        ok = false;
                        break;
                    }
                }
                if (ok)
                {
                    return true;
                }
            }
            return false;
        }

        private static MethodDefinition FindStart(TypeDefinition kernel)
        {
            List<MethodDefinition> matches = StaticVoidMethods(kernel)
                .Where(m => m.HasBody && m.Body.Instructions.Any(
                    i => i.OpCode == OpCodes.Ldstr && (string)i.Operand == "INIT_KRN"))
                .ToList();

            if (matches.Count != 1)
            {
                throw new InvalidOperationException(
                    "structural discovery: expected one StartKernel candidate (INIT_KRN), found " +
                    matches.Count);
            }
            return matches[0];
        }

        private static MethodDefinition FindClose(TypeDefinition kernel, TypeDefinition config, MethodDefinition start)
        {
            List<MethodDefinition> matches = StaticVoidMethods(kernel)
                .Where(m => m != start && m.HasBody && m.Body.Instructions.Any(i =>
                    (i.OpCode == OpCodes.Call || i.OpCode == OpCodes.Callvirt) &&
                    i.Operand is MethodReference &&
                    ((MethodReference)i.Operand).Name == "d" &&
                    ((MethodReference)i.Operand).Parameters.Count == 0 &&
                    ((MethodReference)i.Operand).DeclaringType.FullName == config.FullName))
                .ToList();

            if (matches.Count != 1)
            {
                throw new InvalidOperationException(
                    "structural discovery: expected one CloseKernel candidate, found " +
                    matches.Count);
            }
            return matches[0];
        }

        private static IEnumerable<MethodDefinition> StaticVoidMethods(TypeDefinition type)
        {
            return type.Methods.Where(m => m.IsStatic &&
                                           m.ReturnType.FullName == "System.Void" &&
                                           m.Parameters.Count == 0);
        }

        private static TypeDefinition Resolve(List<TypeDefinition> types, TypeReference reference)
        {
            TypeDefinition resolved = reference.Resolve();
            return resolved != null && types.Contains(resolved) ? resolved : null;
        }

        private static bool IsMarshalByRef(TypeDefinition type)
        {
            TypeReference current = type.BaseType;
            while (current != null)
            {
                if (current.FullName == "System.MarshalByRefObject")
                {
                    return true;
                }
                TypeDefinition resolved;
                try
                {
                    resolved = current.Resolve();
                }
                catch (Exception)
                {
                    return false;
                }
                if (resolved == null)
                {
                    return false;
                }
                current = resolved.BaseType;
            }
            return false;
        }
    }
}
