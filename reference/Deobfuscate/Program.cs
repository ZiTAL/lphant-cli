using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

namespace Deobfuscate;

internal sealed record MemberInfo(string Name, SyntaxNode Decl, string Kind);

internal sealed record Conflict(string TypeName, string Name, string Reason, List<MemberInfo> Members);

internal static class Program
{
    private static readonly string MonoDir = "/usr/lib/mono/4.5";
    private static readonly string[] RefNames =
    {
        "mscorlib", "System", "System.Core", "System.Xml", "System.Web", "System.Drawing",
        "System.Runtime.Remoting", "System.Runtime.Serialization.Formatters.Soap",
        "ICSharpCode.SharpZipLib"
    };

    private static int Main(string[] args)
    {
        if (args.Length < 2)
        {
            Console.Error.WriteLine("usage: deobfuscate plan <file.cs> [--verbose] [--type T]");
            Console.Error.WriteLine("       deobfuscate fastrename <in.cs> <out.cs>");
            return 2;
        }

        return args[0] switch
        {
            "plan" => Plan(args),
            "fastrename" when args.Length >= 3 => FastRename(args[1], args[2]),
            _ => 2,
        };
    }

    // ---------------------------------------------------------------- plan ----

    private static int Plan(string[] args)
    {
        string source = File.ReadAllText(args[1]);
        var tree = CSharpSyntaxTree.ParseText(source, new CSharpParseOptions(LanguageVersion.Preview));
        var root = tree.GetRoot();
        var conflicts = FindConflicts(root).ToList();

        Console.WriteLine($"type declarations: {root.DescendantNodes().OfType<TypeDeclarationSyntax>().Count()}");
        Console.WriteLine($"conflict groups   : {conflicts.Count}");
        Console.WriteLine($"involved members  : {conflicts.Sum(c => c.Members.Count)}");
        Console.WriteLine();
        foreach (var c in conflicts.GroupBy(c => c.Reason).OrderByDescending(g => g.Count()))
            Console.WriteLine($"[{c.Key}] {c.Count()} groups");
        Console.WriteLine();
        Console.WriteLine("top types:");
        foreach (var t in conflicts.GroupBy(c => c.TypeName).OrderByDescending(g => g.Count()).Take(20))
            Console.WriteLine($"  {t.Key,-20} {t.Count()} groups");

        if (args.Contains("--verbose"))
        {
            string only = null;
            int at = Array.IndexOf(args, "--type");
            if (at >= 0 && at + 1 < args.Length) only = args[at + 1];

            Console.WriteLine();
            foreach (var c in conflicts)
            {
                if (only != null && c.TypeName != only) continue;
                Console.WriteLine($"{c.TypeName}.{c.Name} [{c.Reason}]");
                foreach (var m in c.Members) Console.WriteLine("    " + Describe(m));
            }
        }
        return 0;
    }

    // ---------------------------------------------------------- fastrename ----

    private static int FastRename(string input, string output)
    {
        var refs = RefNames.Select(n => MetadataReference.CreateFromFile(Path.Combine(MonoDir, n + ".dll")))
                           .Cast<MetadataReference>().ToList();
        string source = File.ReadAllText(input);

        var tree = CSharpSyntaxTree.ParseText(source, new CSharpParseOptions(LanguageVersion.Preview));
        var compilation = CSharpCompilation.Create(
            "eLePhant", new[] { tree }, refs,
            new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
        var model = compilation.GetSemanticModel(tree);
        var root = tree.GetRoot();

        var symbolRenames = CollectRenames(root, model);
        var patches = CollectPatches(root, model, symbolRenames);
        Console.WriteLine($"symbols to rename: {symbolRenames.Count}");
        Console.WriteLine($"tokens to patch  : {patches.Count}");

        File.WriteAllLines(output + ".renames.txt",
            symbolRenames.Select(kv => kv.Key.ToDisplayString() + " -> " + kv.Value));

        var sb = new StringBuilder(source);
        foreach (var patch in patches.OrderByDescending(p => p.Key))
        {
            var (len, name) = patch.Value;
            sb.Remove(patch.Key, len);
            sb.Insert(patch.Key, name);
        }

        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(output))!);
        File.WriteAllText(output, sb.ToString());
        Console.WriteLine($"written {output}");
        return 0;
    }

    private static readonly Dictionary<string, string> KindPrefix = new()
    {
        ["field"] = "field_",
        ["eventfield"] = "evt_",
        ["property"] = "prop_",
        ["type"] = "T_",
        ["delegate"] = "T_",
        ["method"] = "meth_",
    };

    private static Dictionary<ISymbol, string> CollectRenames(SyntaxNode root, SemanticModel model)
    {
        var renames = new Dictionary<ISymbol, string>(SymbolEqualityComparer.Default);

        void Add(SyntaxNode decl, string newName)
        {
            var sym = model.GetDeclaredSymbol(decl);
            if (sym != null && !renames.ContainsKey(sym)) renames[sym] = newName;
        }

        foreach (var type in root.DescendantNodes().OfType<TypeDeclarationSyntax>())
        {
            string typeName = type.Identifier.ValueText;
            string full = FullName(type);
            var members = DirectMembers(type).ToList();
            var byName = members.GroupBy(m => m.Name).ToList();

            if (byName.Any(g => g.Key == typeName) && !ProtectedType(full))
                Add(type, $"T_{typeName}_{type.SpanStart}");

            foreach (var group in byName)
            {
                var list = group.ToList();
                bool isTypeName = group.Key == typeName;
                if (list.Count < 2)
                {
                    if (isTypeName && ProtectedType(full))
                        foreach (var m in list.Where(m => m.Kind != "method" && !ProtectedMember(full, m)))
                            Add(m.Decl, NewName(m));
                    continue;
                }

                bool methodsOnlyDistinct = list.All(m => m.Kind == "method") &&
                                           SignaturesDistinct(list) &&
                                           !(isTypeName && ProtectedType(full));
                if (methodsOnlyDistinct) continue;

                var methods = list.Where(m => m.Kind == "method").ToList();
                var renamableMethods = methods
                    .Where(m => !ProtectedMember(full, m) && CanRenameMethod(m, model))
                    .ToList();
                var nonMethods = list
                    .Where(m => m.Kind != "method" && !ProtectedMember(full, m))
                    .ToList();

                // Prefer renaming methods (calls resolve by overload); never
                // rename overrides/virtual/abstract/interface implementations.
                if (methods.Count > 0 && renamableMethods.Count == methods.Count &&
                    renamableMethods.Count > 0)
                {
                    foreach (var m in renamableMethods) Add(m.Decl, NewName(m));
                    if (nonMethods.Count > 1)
                        foreach (var m in nonMethods) Add(m.Decl, NewName(m));
                    continue;
                }

                foreach (var m in nonMethods) Add(m.Decl, NewName(m));
                if (nonMethods.Count == 0)
                    foreach (var m in renamableMethods) Add(m.Decl, NewName(m));
            }
        }
        return renames;
    }

    private static Dictionary<int, (int Len, string Name)> CollectPatches(
        SyntaxNode root, SemanticModel model, Dictionary<ISymbol, string> renames)
    {
        var patches = new Dictionary<int, (int, string)>();

        var fieldMap = new Dictionary<INamedTypeSymbol, Dictionary<string, string>>(SymbolEqualityComparer.Default);
        var typeMap = new Dictionary<INamedTypeSymbol, Dictionary<string, string>>(SymbolEqualityComparer.Default);
        var methodMap = new Dictionary<INamedTypeSymbol, Dictionary<string, string>>(SymbolEqualityComparer.Default);

        foreach (var (symbol, newName) in renames)
        {
            INamedTypeSymbol owner = symbol switch
            {
                IFieldSymbol f => f.ContainingType,
                IPropertySymbol p => p.ContainingType,
                IEventSymbol e => e.ContainingType,
                INamedTypeSymbol t => t.ContainingType,
                IMethodSymbol m => m.ContainingType,
                _ => null,
            };
            if (owner == null) continue;

            var target = symbol switch
            {
                INamedTypeSymbol => typeMap,
                IMethodSymbol => methodMap,
                _ => fieldMap,
            };

            if (!target.TryGetValue(owner.OriginalDefinition, out var byName))
            {
                byName = new Dictionary<string, string>();
                target[owner.OriginalDefinition] = byName;
            }
            byName[symbol.Name] = newName;
        }

        void AddToken(SyntaxToken token, string name, bool overwrite = false)
        {
            if (overwrite || !patches.ContainsKey(token.SpanStart))
                patches[token.SpanStart] = (token.Span.Length, name);
        }

        void Add(SyntaxToken token, ISymbol symbol)
        {
            if (symbol != null && renames.TryGetValue(symbol, out var name)) AddToken(token, name);
        }

        static bool IsTypePosition(SyntaxNode node) => node.Parent switch
        {
            TypeArgumentListSyntax => true,
            BaseTypeSyntax => true,
            ArrayTypeSyntax => true,
            NullableTypeSyntax => true,
            TypeOfExpressionSyntax => true,
            QualifiedNameSyntax => true,
            AliasQualifiedNameSyntax => true,
            VariableDeclarationSyntax vd => vd.Type == node,
            ParameterSyntax p => p.Type == node,
            CastExpressionSyntax c => c.Type == node,
            ObjectCreationExpressionSyntax o => o.Type == node,
            MethodDeclarationSyntax m => m.ReturnType == node,
            PropertyDeclarationSyntax p => p.Type == node,
            FieldDeclarationSyntax f => f.Declaration.Type == node,
            _ => false,
        };

        static bool IsValuePosition(SyntaxNode node) => node.Parent switch
        {
            ElementAccessExpressionSyntax ea => ea.Expression == node,
            AssignmentExpressionSyntax => true,
            BinaryExpressionSyntax => true,
            ArgumentSyntax => true,
            EqualsValueClauseSyntax => true,
            ReturnStatementSyntax => true,
            IfStatementSyntax => true,
            WhileStatementSyntax => true,
            ForStatementSyntax => true,
            ExpressionStatementSyntax => true,
            ParenthesizedExpressionSyntax => true,
            ConditionalExpressionSyntax => true,
            InterpolationSyntax => true,
            PrefixUnaryExpressionSyntax => true,
            PostfixUnaryExpressionSyntax => true,
            _ => false,
        };

        void AddByLeftType(SyntaxNode node, SyntaxNode left, SimpleNameSyntax right)
        {
            var leftType = model.GetSymbolInfo(left).Symbol as INamedTypeSymbol
                           ?? model.GetTypeInfo(left).Type as INamedTypeSymbol;
            if (leftType == null) return;

            string name = right.Identifier.ValueText;
            bool leftIsType = left is not ThisExpressionSyntax and not BaseExpressionSyntax
                              && model.GetSymbolInfo(left).Symbol is INamedTypeSymbol;

            bool hasValue = false, hasType = false;
            try
            {
                foreach (var member in leftType.GetMembers(name))
                {
                    if (member is IFieldSymbol or IPropertySymbol or IEventSymbol) hasValue = true;
                    else if (member is INamedTypeSymbol) hasType = true;
                }
            }
            catch (ArgumentException)
            {
                return;
            }

            bool invocation = node.Parent is InvocationExpressionSyntax inv && inv.Expression == node;

            if (invocation)
            {
                if (methodMap.TryGetValue(leftType.OriginalDefinition, out var mm) &&
                    mm.TryGetValue(name, out var mn))
                {
                    AddToken(right.Identifier, mn, overwrite: true);
                    return;
                }
                // A delegate-typed field can also be invoked: `obj.handler()`.
                if (fieldMap.TryGetValue(leftType.OriginalDefinition, out var df) &&
                    df.TryGetValue(name, out var dn))
                {
                    AddToken(right.Identifier, dn, overwrite: true);
                    return;
                }
                if (hasValue) patches.Remove(right.Identifier.SpanStart);
                return;
            }

            if (IsTypePosition(node))
            {
                if (typeMap.TryGetValue(leftType.OriginalDefinition, out var tm) &&
                    tm.TryGetValue(name, out var tn))
                {
                    AddToken(right.Identifier, tn, overwrite: true);
                    return;
                }
                if (hasType) patches.Remove(right.Identifier.SpanStart);
                return;
            }

            bool preferType = leftIsType && !IsValuePosition(node);
            if (preferType &&
                typeMap.TryGetValue(leftType.OriginalDefinition, out var tt) &&
                tt.TryGetValue(name, out var typename))
            {
                AddToken(right.Identifier, typename, overwrite: true);
                return;
            }

            if (fieldMap.TryGetValue(leftType.OriginalDefinition, out var fm) &&
                fm.TryGetValue(name, out var fname))
            {
                AddToken(right.Identifier, fname, overwrite: true);
                return;
            }

            if (typeMap.TryGetValue(leftType.OriginalDefinition, out var t2) &&
                t2.TryGetValue(name, out var t2name))
            {
                AddToken(right.Identifier, t2name, overwrite: true);
                return;
            }

            // The name is an unchanged field/type; drop a wrong method patch.
            if (hasValue || hasType) patches.Remove(right.Identifier.SpanStart);
        }

        static bool IsQualifiedPart(SyntaxNode n) =>
            (n.Parent is MemberAccessExpressionSyntax ma && ma.Name == n) ||
            (n.Parent is QualifiedNameSyntax q && q.Right == n) ||
            (n.Parent is AliasQualifiedNameSyntax aq && aq.Name == n);

        foreach (var node in root.DescendantNodesAndSelf())
        {
            switch (node)
            {
                case IdentifierNameSyntax id when !IsQualifiedPart(id):
                    Add(id.Identifier, ResolveSymbol(model, id, renames));
                    break;
                case GenericNameSyntax gn when !IsQualifiedPart(gn):
                    Add(gn.Identifier, ResolveSymbol(model, gn, renames));
                    break;
                case QualifiedNameSyntax q when q.Right is SimpleNameSyntax qr:
                    Add(qr.Identifier, ResolveSymbol(model, q, renames));
                    AddByLeftType(q, q.Left, qr);
                    break;
                case AliasQualifiedNameSyntax aq:
                    Add(aq.Name.Identifier, ResolveSymbol(model, aq, renames));
                    break;
                case MemberAccessExpressionSyntax ma when ma.Name is SimpleNameSyntax ms:
                    Add(ms.Identifier, ResolveSymbol(model, ma, renames));
                    AddByLeftType(ma, ma.Expression, ms);
                    break;
                case ConstructorDeclarationSyntax ctor:
                    Add(ctor.Identifier, model.GetDeclaredSymbol(
                        ctor.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault() ?? (SyntaxNode)ctor));
                    break;
                case DestructorDeclarationSyntax dtor:
                    Add(dtor.Identifier, model.GetDeclaredSymbol(
                        dtor.Ancestors().OfType<TypeDeclarationSyntax>().FirstOrDefault() ?? (SyntaxNode)dtor));
                    break;
                case BaseTypeDeclarationSyntax t:
                    Add(t.Identifier, model.GetDeclaredSymbol(t));
                    break;
                case DelegateDeclarationSyntax d:
                    Add(d.Identifier, model.GetDeclaredSymbol(d));
                    break;
                case MethodDeclarationSyntax m:
                    Add(m.Identifier, model.GetDeclaredSymbol(m));
                    break;
                case PropertyDeclarationSyntax p:
                    Add(p.Identifier, model.GetDeclaredSymbol(p));
                    break;
                case EventDeclarationSyntax ev:
                    Add(ev.Identifier, model.GetDeclaredSymbol(ev));
                    break;
                case VariableDeclaratorSyntax v:
                    Add(v.Identifier, model.GetDeclaredSymbol(v));
                    break;
                case EnumMemberDeclarationSyntax em:
                    Add(em.Identifier, model.GetDeclaredSymbol(em));
                    break;
            }
        }
        return patches;
    }

    private static ISymbol ResolveSymbol(SemanticModel model, SyntaxNode node, Dictionary<ISymbol, string> renames)
    {
        var info = model.GetSymbolInfo(node);
        if (info.Symbol != null && renames.ContainsKey(info.Symbol)) return info.Symbol;
        foreach (var c in info.CandidateSymbols)
            if (renames.ContainsKey(c)) return c;
        return null;
    }

    // -------------------------------------------------------------- helpers ----

    private static string NewName(MemberInfo m)
    {
        string prefix = KindPrefix.TryGetValue(m.Kind, out var p) ? p : "x_";
        // Methods keep a shared name so overloads stay together; fields and
        // types get a unique suffix so two same-named members can coexist.
        return m.Kind == "method"
            ? $"{prefix}{m.Name}"
            : $"{prefix}{m.Name}_{m.Decl.SpanStart}";
    }

    private static bool ProtectedType(string full) => full is "l7" or "cg";

    private static bool ProtectedMember(string typeFull, MemberInfo m)
    {
        if (typeFull == "l7")
        {
            if (m.Kind == "field" && (m.Name == "k" || m.Name == "c")) return true;
            if (m.Kind == "method" && m.Name is "f" or "b")
            {
                var md = (MethodDeclarationSyntax)m.Decl;
                if (md.ParameterList.Parameters.Count == 0) return true;
            }
        }

        if (typeFull == "ah" && m.Kind == "method" && m.Decl is MethodDeclarationSyntax mm)
        {
            var ps = mm.ParameterList.Parameters;
            string t0 = ps.Count > 0 ? ps[0].Type?.ToString() : null;
            if (m.Name == "c" && ps.Count == 1 && t0 == "string") return true;
            if (m.Name == "t" && ps.Count == 1 && t0 == "string") return true;
            if (m.Name == "b" && ps.Count == 1 && t0 == "string") return true;
            if (m.Name == "b" && ps.Count == 2 && t0 == "string") return true;
        }
        return false;
    }

    private static bool CanRenameMethod(MemberInfo m, SemanticModel model)
    {
        if (m.Decl is not MethodDeclarationSyntax md) return false;
        if (md.Modifiers.Any(SyntaxKind.OverrideKeyword) ||
            md.Modifiers.Any(SyntaxKind.VirtualKeyword) ||
            md.Modifiers.Any(SyntaxKind.AbstractKeyword))
            return false;

        var sym = model.GetDeclaredSymbol(md) as IMethodSymbol;
        if (sym == null) return true;
        if (sym.IsOverride || sym.IsVirtual || sym.IsAbstract) return false;
        if (sym.ContainingType?.TypeKind == TypeKind.Interface) return false;
        if (sym.ExplicitInterfaceImplementations.Length > 0) return false;
        return true;
    }

    private static IEnumerable<Conflict> FindConflicts(SyntaxNode root)
    {
        foreach (var type in root.DescendantNodes().OfType<TypeDeclarationSyntax>())
        {
            string typeName = type.Identifier.ValueText;
            var members = DirectMembers(type).ToList();
            var byName = members.GroupBy(m => m.Name).ToDictionary(g => g.Key, g => g.ToList());

            if (byName.TryGetValue(typeName, out var sameName))
                yield return new Conflict(FullName(type), typeName, "type-name", sameName);

            foreach (var group in byName)
            {
                if (group.Value.Count < 2 || group.Key == typeName) continue;
                if (group.Value.All(m => m.Kind == "method") && SignaturesDistinct(group.Value)) continue;
                yield return new Conflict(FullName(type), group.Key, "duplicate", group.Value);
            }
        }
    }

    private static string FullName(TypeDeclarationSyntax t)
    {
        var parts = new List<string> { t.Identifier.ValueText };
        for (var p = t.Parent; p != null; p = p.Parent)
            if (p is TypeDeclarationSyntax outer) parts.Insert(0, outer.Identifier.ValueText);
        return string.Join(".", parts);
    }

    private static string Describe(MemberInfo m)
    {
        if (m.Decl is MethodDeclarationSyntax md)
            return $"method {md.ReturnType} {md.Identifier}({md.ParameterList.Parameters})";
        if (m.Decl is BaseTypeDeclarationSyntax bt) return $"{bt.Kind()} {bt.Identifier}";
        if (m.Decl is DelegateDeclarationSyntax dd) return $"delegate {dd.Identifier}";
        if (m.Decl is VariableDeclaratorSyntax v) return $"field {v.Identifier}";
        return m.Kind + " " + m.Name;
    }

    private static IEnumerable<MemberInfo> DirectMembers(TypeDeclarationSyntax type)
    {
        foreach (var m in type.Members)
        {
            switch (m)
            {
                case BaseTypeDeclarationSyntax t:
                    yield return new MemberInfo(t.Identifier.ValueText, t, "type");
                    break;
                case DelegateDeclarationSyntax d:
                    yield return new MemberInfo(d.Identifier.ValueText, d, "delegate");
                    break;
                case MethodDeclarationSyntax meth:
                    if (meth.ExplicitInterfaceSpecifier == null)
                        yield return new MemberInfo(meth.Identifier.ValueText, meth, "method");
                    break;
                case PropertyDeclarationSyntax p:
                    yield return new MemberInfo(p.Identifier.ValueText, p, "property");
                    break;
                case EventDeclarationSyntax e:
                    yield return new MemberInfo(e.Identifier.ValueText, e, "event");
                    break;
                case EventFieldDeclarationSyntax ef:
                    foreach (var v in ef.Declaration.Variables)
                        yield return new MemberInfo(v.Identifier.ValueText, v, "eventfield");
                    break;
                case FieldDeclarationSyntax f:
                    foreach (var v in f.Declaration.Variables)
                        yield return new MemberInfo(v.Identifier.ValueText, v, "field");
                    break;
                default:
                    break;
            }
        }
    }

    private static bool SignatureMatches(IMethodSymbol a, IMethodSymbol b)
    {
        if (a.Parameters.Length != b.Parameters.Length) return false;
        for (int i = 0; i < a.Parameters.Length; i++)
            if (!SymbolEqualityComparer.Default.Equals(a.Parameters[i].Type, b.Parameters[i].Type))
                return false;
        return true;
    }

    private static bool SignaturesDistinct(List<MemberInfo> methods)
    {
        var sigs = new HashSet<string>();
        foreach (var m in methods)
        {
            var md = (MethodDeclarationSyntax)m.Decl;
            string sig = (md.TypeParameterList?.Parameters.Count ?? 0) + ":" +
                         string.Join(",", md.ParameterList.Parameters.Select(p =>
                             (p.Modifiers.Any(SyntaxKind.RefKeyword) ? "ref:" : "") + p.Type?.ToString()));
            if (!sigs.Add(sig)) return false;
        }
        return true;
    }
}
